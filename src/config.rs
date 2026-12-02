use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// Actions of a single application.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Actions {
    pub activate: Vec<String>,
    pub deactivate: Vec<String>,
}

/// Returns `<dir>/<app>.jsonc`.
pub fn path(dir: &Path, app: &str) -> Result<PathBuf, Box<dyn Error>> {
    // Applications choose their own ID, so it must not be able to point outside of `dir`.
    if app.contains('/') {
        return Err("application ID contains '/'".into());
    }
    Ok(dir.join(format!("{app}.jsonc")))
}

/// Reads `<dir>/<app>.jsonc`. An application without a file has no actions.
pub fn load(dir: &Path, app: &str) -> Result<Actions, Box<dyn Error>> {
    let path = path(dir, app)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Actions::default()),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    jsonc_parser::parse_to_serde_value(&text, &Default::default())
        .map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Creates `<dir>/<app>.jsonc` without actions, and `dir` if needed. Fails if the file exists.
pub fn create(dir: &Path, app: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = path(dir, app)?;
    let text = format!(
        r#"{{
  // run when {app} gains focus
  "activate": [],
  // run when {app} loses focus
  "deactivate": []
}}
"#
    );
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::File::create_new(&path)?.write_all(text.as_bytes())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fwa-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_comments_and_trailing_commas() {
        let dir = dir("parse");
        let text = r#"{
            // line comment
            "activate": ["echo 'http://x' // y", "two",], /* block */
        }"#;
        fs::write(dir.join("org.kde.konsole.jsonc"), text).unwrap();
        let actions = load(&dir, "org.kde.konsole").unwrap();
        assert_eq!(actions.activate, ["echo 'http://x' // y", "two"]);
        assert!(actions.deactivate.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_file_means_no_actions() {
        let dir = dir("missing");
        assert_eq!(load(&dir, "firefox").unwrap(), Actions::default());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_invalid_files() {
        let dir = dir("invalid");
        for text in ["", "{", r#"{"activat": []}"#, r#"{"activate": "x"}"#] {
            fs::write(dir.join("app.jsonc"), text).unwrap();
            assert!(load(&dir, "app").is_err(), "accepted {text:?}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn created_file_has_no_actions() {
        let dir = dir("create");
        let actions_dir = dir.join("actions");
        let path = create(&actions_dir, "org.kde.konsole").unwrap();
        assert_eq!(path, actions_dir.join("org.kde.konsole.jsonc"));
        assert_eq!(
            load(&actions_dir, "org.kde.konsole").unwrap(),
            Actions::default()
        );
        // An existing file is not overwritten.
        fs::write(&path, r#"{"activate": ["true"]}"#).unwrap();
        assert!(create(&actions_dir, "org.kde.konsole").is_err());
        assert_eq!(
            load(&actions_dir, "org.kde.konsole").unwrap().activate,
            ["true"]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn app_id_cannot_leave_the_directory() {
        let dir = dir("traversal");
        fs::create_dir_all(dir.join("actions")).unwrap();
        fs::write(dir.join("evil.jsonc"), r#"{"activate": ["true"]}"#).unwrap();
        assert!(load(&dir.join("actions"), "../evil").is_err());
        assert!(create(&dir.join("actions"), "../evil").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
