use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use tokio::{process::Command, sync::mpsc::UnboundedReceiver};

use focuswindowactions_core::config;

/// Runs the actions for every application change received through `focus`.
///
/// Commands run one after another, so that the commands of a quick series of changes can not
/// overtake each other. `silent` suppresses the log of changes and commands, but not of errors.
pub async fn run(mut focus: UnboundedReceiver<String>, config_dir: PathBuf, silent: bool) {
    let mut current = String::new();
    while let Some(app) = focus.recv().await {
        // Switching between windows of the same application is not a change.
        if app == current {
            continue;
        }
        let previous = std::mem::replace(&mut current, app);

        if !silent {
            println!("focus: {previous:?} -> {current:?}");
        }
        for command in load(&config_dir, &previous).deactivate {
            execute(&command, silent).await;
        }
        for command in load(&config_dir, &current).activate {
            execute(&command, silent).await;
        }
    }
}

fn load(config_dir: &Path, app: &str) -> config::Actions {
    if app.is_empty() {
        return config::Actions::default();
    }
    config::load(config_dir, app).unwrap_or_else(|e| {
        eprintln!("ignoring actions of {app:?}: {e}");
        config::Actions::default()
    })
}

async fn execute(command: &str, silent: bool) {
    if !silent {
        println!("running: {command}");
    }
    let status = Command::new("sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::null())
        .status()
        .await;
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("command failed ({status}): {command}"),
        Err(e) => eprintln!("command could not be started ({e}): {command}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn runs_actions_in_order_on_application_change() {
        let dir = std::env::temp_dir().join(format!("fwa-{}-run", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let log = dir.join("log");
        for app in ["a", "b"] {
            // The slow, failing first command must neither be overtaken nor stop the second one.
            let text = format!(
                r#"{{"activate": ["sleep 0.1; echo +{app} >> '{log}'; exit 1", "echo +{app}2 >> '{log}'"],
                    "deactivate": ["echo -{app} >> '{log}'"]}}"#,
                log = log.display()
            );
            fs::write(dir.join(format!("{app}.jsonc")), text).unwrap();
        }

        let (tx, rx) = mpsc::unbounded_channel();
        for app in ["a", "a", "b", "", "unknown", "a"] {
            tx.send(app.to_string()).unwrap();
        }
        drop(tx);
        run(rx, dir.clone(), false).await;

        let log = fs::read_to_string(log).unwrap();
        let lines: Vec<_> = log.lines().collect();
        assert_eq!(lines, ["+a", "+a2", "-a", "+b", "+b2", "-b", "+a", "+a2"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
