mod actions;
mod config;
mod kwin;

use std::{env, error::Error, path::PathBuf, process::ExitCode};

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

    /// Print the application ID of the window clicked next, then exit
    #[arg(long, conflicts_with_all = ["config", "silent"])]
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
    if args.find_app_id {
        eprintln!("Click a window to print the ID of its application.");
        println!("{}", kwin::query_app_id().await?);
        return Ok(());
    }

    let config_dir = match args.config {
        Some(dir) => dir,
        None => env::home_dir()
            .ok_or("home directory is unknown")?
            .join(".local/share/focuswindowactions/actions"),
    };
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
