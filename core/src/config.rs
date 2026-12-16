use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use jsonc_parser::cst::{CstArray, CstInputValue, CstRootNode};
use serde::Deserialize;

/// Actions of a single application.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Actions {
    pub activate: Vec<String>,
    pub deactivate: Vec<String>,
}

/// Returns `~/.local/share/focuswindowactions/actions`.
pub fn default_dir() -> Result<PathBuf, Box<dyn Error>> {
    Ok(env::home_dir()
        .ok_or("home directory is unknown")?
        .join(".local/share/focuswindowactions/actions"))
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
    parse(&text).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn parse(text: &str) -> Result<Actions, jsonc_parser::errors::ParseError> {
    jsonc_parser::parse_to_serde_value(text, &Default::default())
}

/// Returns the IDs of all applications with a file in `dir`, sorted.
pub fn list(dir: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display()).into()),
    };
    let mut apps = Vec::new();
    for entry in entries {
        let name = entry
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .file_name();
        if let Some(app) = name.to_str().and_then(|name| name.strip_suffix(".jsonc"))
            && !app.is_empty()
        {
            apps.push(app.to_owned());
        }
    }
    apps.sort();
    Ok(apps)
}

fn template(app: &str) -> String {
    format!(
        r#"{{
  // run when {app} gains focus
  "activate": [],
  // run when {app} loses focus
  "deactivate": []
}}
"#
    )
}

/// Creates `<dir>/<app>.jsonc` without actions, and `dir` if needed. Fails if the file exists.
pub fn create(dir: &Path, app: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = path(dir, app)?;
    let text = template(app);
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::File::create_new(&path)?.write_all(text.as_bytes())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Writes `actions` to `<dir>/<app>.jsonc`, creating the file and `dir` if needed.
///
/// Only the commands that changed are replaced, so comments and formatting are kept.
pub fn save(dir: &Path, app: &str, actions: &Actions) -> Result<(), Box<dyn Error>> {
    let path = path(dir, app)?;
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => template(app),
        Err(e) => return Err(error(&e).into()),
    };

    let root = CstRootNode::parse(&text, &Default::default()).map_err(|e| error(&e))?;
    let object = root.object_value().ok_or_else(|| error(&"not an object"))?;
    for (key, commands) in [
        ("activate", &actions.activate),
        ("deactivate", &actions.deactivate),
    ] {
        if !commands.is_empty() || object.get(key).is_some() {
            replace_commands(&object.array_value_or_set(key), commands);
        }
    }
    let text = root.to_string();
    // Never write a file that would be read differently than intended.
    if parse(&text).ok().as_ref() != Some(actions) {
        return Err(error(&"could not update the file").into());
    }

    // The service may read the file at any time, so replace it in one step. Write through a
    // symbolic link instead of replacing it, which is common for files kept elsewhere.
    let target = fs::canonicalize(&path).unwrap_or(path.clone());
    let temp = target.with_extension("jsonc.tmp");
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(&temp, &text)?;
        fs::rename(&temp, &target)
    };
    write().map_err(|e| error(&e).into())
}

/// Makes `array` contain `commands`. Only the elements between the unchanged commands at the
/// start and at the end are replaced, so that comments stay next to their commands.
fn replace_commands(array: &CstArray, commands: &[String]) {
    let elements = array.elements();
    let old: Vec<_> = elements
        .iter()
        .map(|element| element.as_string_lit()?.decoded_value().ok())
        .collect();
    let unchanged = |(old, new): &(&Option<String>, &String)| old.as_ref() == Some(*new);
    let start = old.iter().zip(commands).take_while(unchanged).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(commands[start..].iter().rev())
        .take_while(unchanged)
        .count();
    let old = &elements[start..elements.len() - end];
    let new = &commands[start..commands.len() - end];

    for (index, (element, command)) in old.iter().zip(new).enumerate() {
        let value = CstInputValue::String(command.clone());
        match element.as_string_lit() {
            Some(string) => drop(string.replace_with(value)),
            None => {
                element.clone().remove();
                array.insert(start + index, value);
            }
        }
    }
    for element in old.iter().skip(new.len()) {
        element.clone().remove();
    }
    for (index, command) in new.iter().enumerate().skip(old.len()) {
        array.insert(start + index, CstInputValue::String(command.clone()));
    }
    // Commands are often long, so do not put several of them on one line, as for `[]`.
    if elements.is_empty() && commands.len() > 1 {
        array.ensure_multiline();
    }
}

/// Deletes `<dir>/<app>.jsonc`.
pub fn remove(dir: &Path, app: &str) -> Result<(), Box<dyn Error>> {
    let path = path(dir, app)?;
    fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()).into())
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

    fn actions(activate: &[&str], deactivate: &[&str]) -> Actions {
        let strings = |commands: &[&str]| commands.iter().map(|c| c.to_string()).collect();
        Actions {
            activate: strings(activate),
            deactivate: strings(deactivate),
        }
    }

    #[test]
    fn saving_keeps_comments() {
        let dir = dir("save");
        let path = dir.join("app.jsonc");
        fs::write(
            &path,
            r#"{
  // top
  "activate": [
    // about a
    "a",
    "b", // about b
    // about c
    "c",
  ],
}
"#,
        )
        .unwrap();

        save(&dir, "app", &actions(&["a", "c"], &[])).unwrap();
        save(&dir, "app", &actions(&["a", "x", "c"], &["d"])).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            r#"{
  // top
  "activate": [
    // about a
    "a",
    "x",
    // about c
    "c",
  ],
  "deactivate": ["d"],
}
"#
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_creates_missing_files() {
        let dir = dir("save-new");
        let actions_dir = dir.join("actions");
        let saved = actions(&["one", r#"echo "two" \ 'three'"#], &[]);
        save(&actions_dir, "app", &saved).unwrap();
        assert_eq!(load(&actions_dir, "app").unwrap(), saved);
        assert_eq!(
            fs::read_to_string(actions_dir.join("app.jsonc")).unwrap(),
            r#"{
  // run when app gains focus
  "activate": [
    "one",
    "echo \"two\" \\ 'three'"
  ],
  // run when app loses focus
  "deactivate": []
}
"#
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_writes_through_symbolic_links() {
        let dir = dir("save-link");
        fs::create_dir_all(dir.join("actions")).unwrap();
        fs::write(dir.join("target.jsonc"), "{}").unwrap();
        std::os::unix::fs::symlink(dir.join("target.jsonc"), dir.join("actions/app.jsonc"))
            .unwrap();
        save(&dir.join("actions"), "app", &actions(&["a"], &[])).unwrap();
        assert!(dir.join("actions/app.jsonc").is_symlink());
        assert_eq!(load(&dir, "target").unwrap().activate, ["a"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lists_and_removes_files() {
        let dir = dir("list");
        assert!(list(&dir.join("missing")).unwrap().is_empty());
        for name in ["b.jsonc", "a.b.jsonc", "c.json", ".jsonc", "d.jsonc.tmp"] {
            fs::write(dir.join(name), "{}").unwrap();
        }
        assert_eq!(list(&dir).unwrap(), ["a.b", "b"]);
        remove(&dir, "b").unwrap();
        assert_eq!(list(&dir).unwrap(), ["a.b"]);
        assert!(remove(&dir, "b").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn app_id_cannot_leave_the_directory() {
        let dir = dir("traversal");
        fs::create_dir_all(dir.join("actions")).unwrap();
        fs::write(dir.join("evil.jsonc"), r#"{"activate": ["true"]}"#).unwrap();
        assert!(load(&dir.join("actions"), "../evil").is_err());
        assert!(create(&dir.join("actions"), "../evil").is_err());
        assert!(save(&dir.join("actions"), "../evil", &Actions::default()).is_err());
        assert!(remove(&dir.join("actions"), "../evil").is_err());
        assert!(dir.join("evil.jsonc").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
