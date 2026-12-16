//! Focus tracking for KDE Plasma 6 (Wayland).
//!
//! KWin has no D-Bus signal for focus changes, so a small script is loaded into KWin which calls
//! back into this process whenever another window is activated.

use std::{collections::HashMap, env, error::Error, fs, path::PathBuf};

use futures_util::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use zbus::{
    Connection, OwnedVariant, connection,
    fdo::{DBusProxy, NameOwnerChangedStream},
    interface, proxy,
};

const OBJECT_PATH: &str = "/org/focuswindowactions";
const KWIN_SERVICE: &str = "org.kde.KWin";
const SCRIPT: &str = include_str!("kwin_script.js");

#[proxy(
    interface = "org.kde.kwin.Scripting",
    default_service = "org.kde.KWin",
    default_path = "/Scripting"
)]
trait Scripting {
    #[zbus(name = "loadScript")]
    fn load_script(&self, path: &str, name: &str) -> zbus::Result<i32>;

    #[zbus(name = "unloadScript")]
    fn unload_script(&self, name: &str) -> zbus::Result<bool>;
}

#[proxy(
    interface = "org.kde.KWin",
    default_service = "org.kde.KWin",
    default_path = "/KWin"
)]
trait KWin {
    #[zbus(name = "queryWindowInfo")]
    fn query_window_info(&self) -> zbus::Result<HashMap<String, OwnedVariant>>;
}

#[proxy(interface = "org.kde.kwin.Script", default_service = "org.kde.KWin")]
trait Script {
    #[zbus(name = "run")]
    fn run(&self) -> zbus::Result<()>;
}

/// D-Bus object called by the KWin script.
struct Tracker {
    focus: UnboundedSender<String>,
}

#[interface(name = "org.focuswindowactions.Tracker")]
impl Tracker {
    fn focus_changed(&self, app: String) {
        // Only fails if the receiver is gone, i.e. the program is exiting.
        let _ = self.focus.send(app);
    }
}

/// Lets the user click a window and returns the ID of its application.
pub async fn query_app_id() -> Result<String, Box<dyn Error>> {
    let connection = Connection::session().await?;
    let info = KWinProxy::new(&connection)
        .await?
        .query_window_info()
        .await?;
    let class = info
        .get("resourceClass")
        .ok_or("KWin reported no window class")?;
    Ok(String::try_from(class.try_clone()?)?)
}

pub struct FocusTracker {
    script_name: String,
    scripting: ScriptingProxy<'static>,
    kwin_owner: NameOwnerChangedStream,
    // Keeps the D-Bus service alive.
    _connection: Connection,
}

impl FocusTracker {
    /// Starts sending the ID of the focused application to `focus`, beginning with the current
    /// one. An empty ID means that no window has the focus.
    ///
    /// `name` names the D-Bus service (`org.<name>`) and the KWin script, so that programs with
    /// different names can track the focus at the same time. Only one tracker per name can run.
    pub async fn start(name: &str, focus: UnboundedSender<String>) -> Result<Self, Box<dyn Error>> {
        let service = format!("org.{name}");
        let connection = connection::Builder::session()
            // Only one instance may run; without these, a second one would take over the name.
            .allow_name_replacements(false)
            .replace_existing_names(false)
            .name(service.as_str())
            .serve_at(OBJECT_PATH, Tracker { focus })
            .build()
            .await?;

        let kwin_owner = DBusProxy::new(&connection)
            .await?
            .receive_name_owner_changed_with_args(&[(0, KWIN_SERVICE)])
            .await?;

        let script_path =
            PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?)
                .join(format!("{name}.js"));
        fs::write(&script_path, SCRIPT.replace("%SERVICE%", &service))?;
        let script_path = script_path
            .to_str()
            .ok_or("XDG_RUNTIME_DIR is not valid UTF-8")?;

        let scripting = ScriptingProxy::new(&connection).await?;
        // A previous instance that was killed may have left its script behind.
        scripting.unload_script(name).await?;
        let id = scripting.load_script(script_path, name).await?;
        if id < 0 {
            return Err("KWin refused to load the script".into());
        }
        ScriptProxy::builder(&connection)
            .path(format!("/Scripting/Script{id}"))
            .build()
            .await?
            .run()
            .await?;

        Ok(Self {
            script_name: name.to_owned(),
            scripting,
            kwin_owner,
            _connection: connection,
        })
    }

    /// Waits until KWin (or the session bus) goes away, taking the loaded script with it.
    pub async fn wait_for_kwin_exit(&mut self) {
        self.kwin_owner.next().await;
    }

    pub async fn stop(self) -> zbus::Result<()> {
        self.scripting.unload_script(&self.script_name).await?;
        Ok(())
    }
}
