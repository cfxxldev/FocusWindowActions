mod actions;
mod config;
mod kwin;

use std::{
    env,
    error::Error,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;
use tokio::{
    select,
    signal::unix::{SignalKind, signal},
    sync::mpsc,
};

/// Runs shell commands when an application gains or loses focus.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Directory containing one <application ID>.jsonc file per application
    /// [default: ~/.local/share/focuswindowactions/actions/]
    #[arg(long, value_name = "DIR")]
    config: Option<PathBuf>,

    /// Do not log application changes and executed commands; warnings and errors are still logged
    #[arg(long)]
    silent: bool,

    /// Print the application ID of the window clicked next, offer to create its configuration
    /// file if there is none, then exit
    #[arg(long, conflicts_with = "silent")]
    find_app_id: bool,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run(Args::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let config_dir = match args.config {
        Some(dir) => dir,
        None => env::home_dir()
            .ok_or("home directory is unknown")?
            .join(".local/share/focuswindowactions/actions"),
    };

    if args.find_app_id {
        eprintln!("Click a window to print the ID of its application.");
        let app = kwin::query_app_id().await?;
        println!("{app}");
        return offer_config_file(&config_dir, &app);
    }

    if !config_dir.is_dir() {
        eprintln!("warning: {} is not a directory", config_dir.display());
    }

    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigint = signal(SignalKind::interrupt())?;

    let (focus_tx, focus_rx) = mpsc::unbounded_channel();
    let mut tracker = kwin::FocusTracker::start(focus_tx).await?;
    tokio::spawn(actions::run(focus_rx, config_dir, args.silent));

    select! {
        _ = sigterm.recv() => {}
        _ = sigint.recv() => {}
        // Let the service manager restart us once KWin is back.
        () = tracker.wait_for_kwin_exit() => return Err("KWin exited".into()),
    }
    tracker.stop().await?;
    Ok(())
}

/// Asks whether to create the configuration file of `app` if it has none.
fn offer_config_file(dir: &Path, app: &str) -> Result<(), Box<dyn Error>> {
    // Only ask a person, not a script that reads the ID.
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || app.is_empty() {
        return Ok(());
    }
    let Ok(path) = config::path(dir, app) else {
        return Ok(());
    };
    if path.exists() {
        return Ok(());
    }

    eprint!("{} does not exist. Create it? [y/N] ", path.display());
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        eprintln!("Created {}", config::create(dir, app)?.display());
    }
    Ok(())
}
