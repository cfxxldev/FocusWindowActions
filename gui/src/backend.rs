//! The QObject behind the QML user interface.
//!
//! Slow work (KWin, systemctl) runs on a Tokio runtime and reports back to the Qt thread through
//! `qt_thread().queue(..)`.

use std::{
    path::PathBuf,
    pin::Pin,
    sync::{OnceLock, mpsc as std_mpsc},
    time::Duration,
};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use focuswindowactions_core::{config, kwin};
use tokio::{
    process::Command,
    runtime::Runtime,
    select,
    signal::unix::{SignalKind, signal},
    sync::{mpsc, oneshot},
};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    // QML sees camelCase names, e.g. errorOccurred for error_occurred.
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// IDs of the applications that have a configuration file
        #[qproperty(QStringList, apps)]
        /// Saved commands of the application last passed to `load` or `save`
        #[qproperty(QStringList, activate)]
        #[qproperty(QStringList, deactivate)]
        /// ActiveState of the service, e.g. "active", or "not installed"
        #[qproperty(QString, service_status)]
        /// Whether the user is asked to click a window
        #[qproperty(bool, picking)]
        type Backend = super::BackendRust;

        /// Reads the list of applications.
        #[qinvokable]
        fn reload(self: Pin<&mut Backend>);

        /// Reads the commands of `app` into `activate` and `deactivate`.
        #[qinvokable]
        fn load(self: Pin<&mut Backend>, app: &QString) -> bool;

        /// Saves the commands of `app`, leaving out empty ones, and reads them back.
        #[qinvokable]
        fn save(
            self: Pin<&mut Backend>,
            app: &QString,
            activate: &QStringList,
            deactivate: &QStringList,
        ) -> bool;

        /// Creates the configuration file of `app` unless it exists.
        #[qinvokable]
        fn create(self: Pin<&mut Backend>, app: &QString) -> bool;

        /// Deletes the configuration file of `app`.
        #[qinvokable]
        fn remove(self: Pin<&mut Backend>, app: &QString) -> bool;

        /// Lets the user click a window, then emits `window_picked`.
        #[qinvokable]
        fn pick_window(self: Pin<&mut Backend>);

        /// Runs `systemctl --user <action>` for the service, then updates `service_status`.
        #[qinvokable]
        fn control_service(self: Pin<&mut Backend>, action: &QString);

        #[qinvokable]
        fn refresh_service_status(self: Pin<&mut Backend>);

        #[qsignal]
        fn window_picked(self: Pin<&mut Backend>, app: QString);

        /// A change of the focused application, or a problem of the focus log.
        ///
        /// QML translates `text` and replaces its %1 with `detail`, which is empty if there is no
        /// %1. New texts must be added to `backendTexts` in Main.qml.
        #[qsignal]
        fn logged(self: Pin<&mut Backend>, text: QString, detail: QString);

        /// `text` and `detail` are the same as for `logged`.
        #[qsignal]
        fn error_occurred(self: Pin<&mut Backend>, text: QString, detail: QString);

        /// SIGINT or SIGTERM was received.
        #[qsignal]
        fn quit_requested(self: Pin<&mut Backend>);
    }

    impl cxx_qt::Threading for Backend {}
    impl cxx_qt::Initialize for Backend {}
}

/// Name of the systemd user unit, and of the focus tracker of the service.
const SERVICE: &str = "focuswindowactions";
/// Name of the GUI's own focus tracker, which runs next to the one of the service.
const TRACKER: &str = "focuswindowactions_gui";

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("could not start the Tokio runtime")
    })
}

#[derive(Default)]
pub struct BackendRust {
    apps: QStringList,
    activate: QStringList,
    deactivate: QStringList,
    service_status: QString,
    picking: bool,
    config_dir: PathBuf,
    focus_log: Option<FocusLog>,
}

/// The running focus log, stopped when the backend is dropped.
struct FocusLog {
    stop: oneshot::Sender<()>,
    stopped: std_mpsc::Receiver<()>,
}

impl Drop for BackendRust {
    fn drop(&mut self) {
        // Wait for the KWin script to be unloaded, it would otherwise stay loaded.
        if let Some(log) = self.focus_log.take() {
            let _ = log.stop.send(());
            let _ = log.stopped.recv_timeout(Duration::from_secs(2));
        }
    }
}

impl cxx_qt::Initialize for qobject::Backend {
    fn initialize(mut self: Pin<&mut Self>) {
        match config::default_dir() {
            Ok(dir) => self.as_mut().rust_mut().config_dir = dir,
            Err(e) => self.as_mut().error(e),
        }

        let qt = self.qt_thread();
        let (stop, stop_rx) = oneshot::channel();
        let (stopped_tx, stopped) = std_mpsc::channel();
        runtime().spawn(async move {
            log_focus(qt, stop_rx).await;
            let _ = stopped_tx.send(());
        });
        self.as_mut().rust_mut().focus_log = Some(FocusLog { stop, stopped });

        // Quit cleanly, so that the focus log is stopped.
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (Ok(mut sigterm), Ok(mut sigint)) = (
                signal(SignalKind::terminate()),
                signal(SignalKind::interrupt()),
            ) else {
                return;
            };
            select! {
                _ = sigterm.recv() => {}
                _ = sigint.recv() => {}
            }
            let _ = qt.queue(|backend| backend.quit_requested());
        });

        self.as_mut().reload();
        self.refresh_service_status();
    }
}

impl qobject::Backend {
    fn error(self: Pin<&mut Self>, error: impl ToString) {
        self.error_with_text("%1", error);
    }

    fn error_with_text(self: Pin<&mut Self>, text: &str, detail: impl ToString) {
        self.error_occurred(QString::from(text), QString::from(&detail.to_string()));
    }

    fn reload(mut self: Pin<&mut Self>) {
        match config::list(&self.config_dir) {
            Ok(apps) => self.set_apps(apps.iter().map(QString::from).collect()),
            Err(e) => self.as_mut().error(e),
        }
    }

    fn load(mut self: Pin<&mut Self>, app: &QString) -> bool {
        match config::load(&self.config_dir, &app.to_string()) {
            Ok(actions) => {
                self.as_mut().set_commands(&actions);
                true
            }
            Err(e) => {
                self.as_mut().set_commands(&config::Actions::default());
                self.error(e);
                false
            }
        }
    }

    fn set_commands(mut self: Pin<&mut Self>, actions: &config::Actions) {
        let list = |commands: &[String]| commands.iter().map(QString::from).collect();
        self.as_mut().set_activate(list(&actions.activate));
        self.set_deactivate(list(&actions.deactivate));
    }

    fn save(
        mut self: Pin<&mut Self>,
        app: &QString,
        activate: &QStringList,
        deactivate: &QStringList,
    ) -> bool {
        let list = |commands: &QStringList| {
            commands
                .iter()
                .map(QString::to_string)
                .filter(|command| !command.trim().is_empty())
                .collect()
        };
        let actions = config::Actions {
            activate: list(activate),
            deactivate: list(deactivate),
        };
        match config::save(&self.config_dir, &app.to_string(), &actions) {
            Ok(()) => {
                self.as_mut().set_commands(&actions);
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }

    fn create(self: Pin<&mut Self>, app: &QString) -> bool {
        let app = app.to_string();
        if app.is_empty() {
            self.error_with_text("The application ID is empty.", "");
            return false;
        }
        let exists = config::path(&self.config_dir, &app).map(|path| path.exists());
        let result = match exists {
            Ok(true) => Ok(()),
            Ok(false) => config::create(&self.config_dir, &app).map(drop),
            Err(e) => Err(e),
        };
        match result {
            Ok(()) => {
                self.reload();
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }

    fn remove(mut self: Pin<&mut Self>, app: &QString) -> bool {
        let result = config::remove(&self.config_dir, &app.to_string());
        self.as_mut().reload();
        match result {
            Ok(()) => true,
            Err(e) => {
                self.error(e);
                false
            }
        }
    }

    fn pick_window(mut self: Pin<&mut Self>) {
        if self.picking {
            return;
        }
        self.as_mut().set_picking(true);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = kwin::query_app_id().await.map_err(|e| e.to_string());
            let _ = qt.queue(move |mut backend| {
                backend.as_mut().set_picking(false);
                match result {
                    Ok(app) => backend.window_picked(QString::from(&app)),
                    Err(e) => backend.error_with_text("No window was picked: %1", e),
                }
            });
        });
    }

    fn control_service(self: Pin<&mut Self>, action: &QString) {
        let action = action.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = systemctl(&[&action]).await;
            let status = service_status().await;
            let _ = qt.queue(move |mut backend| {
                backend.as_mut().set_service_status(QString::from(&status));
                if let Err(e) = result {
                    backend.error_with_text(&format!("Could not {action} the service: %1"), e);
                }
            });
        });
    }

    fn refresh_service_status(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let status = service_status().await;
            let _ = qt.queue(move |backend| backend.set_service_status(QString::from(&status)));
        });
    }
}

/// Runs `systemctl --user <args> focuswindowactions` and returns its output.
async fn systemctl(args: &[&str]) -> Result<String, String> {
    let output = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .arg(SERVICE)
        .output()
        .await
        .map_err(|e| format!("systemctl could not be started: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(match stderr.trim() {
            "" => format!("systemctl failed ({})", output.status),
            stderr => stderr.to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn service_status() -> String {
    let output = match systemctl(&["show", "--property=LoadState,ActiveState"]).await {
        Ok(output) => output,
        Err(e) => return format!("unknown ({e})"),
    };
    let property = |name: &str| {
        output
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or("unknown")
            .to_owned()
    };
    if property("LoadState") == "not-found" {
        return "not installed".to_owned();
    }
    property("ActiveState")
}

/// Logs every change of the focused application until `stop` fires.
async fn log_focus(qt: CxxQtThread<qobject::Backend>, mut stop: oneshot::Receiver<()>) {
    let log = |text: &'static str, detail: String| {
        let _ = qt.queue(move |backend| {
            backend.logged(QString::from(text), QString::from(&detail));
        });
    };
    let (focus_tx, mut focus) = mpsc::unbounded_channel();
    let mut tracker = match kwin::FocusTracker::start(TRACKER, focus_tx).await {
        Ok(tracker) => tracker,
        Err(e) => return log("The focus log is not available: %1", e.to_string()),
    };

    let mut current = String::new();
    loop {
        select! {
            Some(app) = focus.recv() => {
                // Like the service, ignore switches between windows of the same application.
                if app != current {
                    log("%1", format!("{current:?} -> {app:?}"));
                    current = app;
                }
            }
            () = tracker.wait_for_kwin_exit() => {
                return log("KWin exited, the focus log stopped.", String::new());
            }
            _ = &mut stop => break,
        }
    }
    if let Err(e) = tracker.stop().await {
        eprintln!("could not unload the KWin script: {e}");
    }
}
