//! The settings, and what is kept of the pen. The settings are in `~/.3pino-works/hastrok/settings.jsonc`, as with
//! the other 3pino Works apps: the user may edit it, and a sync may carry it to other devices. The pen in use is
//! kept with this device's records.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};
use tauri_kit::app_paths::jsonc;

use crate::memos::write_file;

/// What the screen keeps that is a setting.
const SETTINGS: [&str; 5] = ["background", "grid", "colors", "oklch", "customColors"];
/// What it keeps that is only what this device last used.
const IN_USE: [&str; 2] = ["color", "width"];

fn in_use(local: &Path) -> PathBuf {
    local.join("pen.json")
}

/// The entries of a file of settings; none when it is missing or cannot be read.
pub fn entries(file: &Path) -> Map<String, Value> {
    match fs::read(file)
        .ok()
        .and_then(|bytes| jsonc::parse_value(&bytes).ok())
    {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Set one setting, keeping the others and the comments. A file that cannot be read is not written over.
pub fn set_setting(file: &Path, key: &str, value: &Value) -> Result<(), String> {
    jsonc::update_file(file, key, value)
        .map(drop)
        .map_err(|e| e.to_string())
}

/// What the screen keeps: of the settings in `file`, and of the pen in use in `local`.
pub fn get(file: &Path, local: &Path) -> Map<String, Value> {
    let mut kept = entries(file);
    kept.retain(|key, _| SETTINGS.contains(&key.as_str()));
    let mut used = entries(&in_use(local));
    used.retain(|key, _| IN_USE.contains(&key.as_str()));
    kept.append(&mut used);
    kept
}

/// Keep what `changed` names, each in its place. One that cannot be written does not stop the others.
pub fn set(file: &Path, local: &Path, changed: Map<String, Value>) -> Result<(), String> {
    let mut used = entries(&in_use(local));
    let mut of_use = false;
    let mut failed = None;
    for (key, value) in changed {
        if IN_USE.contains(&key.as_str()) {
            used.insert(key, value);
            of_use = true;
        } else if SETTINGS.contains(&key.as_str()) {
            if let Err(error) = set_setting(file, &key, &value) {
                failed = Some(error);
            }
        }
    }
    if of_use {
        let text = Value::Object(used).to_string();
        write_file(&in_use(local), text.as_bytes()).map_err(|e| e.to_string())?;
    }
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::temporary;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn keeps_the_settings_apart_from_the_pen_in_use() {
        let root = temporary("prefs");
        let (file, local) = (root.join("settings.jsonc"), root.join("app/local"));
        assert_eq!(get(&file, &local), Map::new());
        let changed = object(json!({
            "background": "cream", "grid": true, "color": "#d93025", "width": 6, "other": 1
        }));
        set(&file, &local, changed).unwrap();
        assert_eq!(
            get(&file, &local),
            object(json!({ "background": "cream", "grid": true, "color": "#d93025", "width": 6 }))
        );
        assert!(!entries(&file).contains_key("color"));
        assert!(!entries(&file).contains_key("other"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn keeps_what_was_written_by_hand() {
        let root = temporary("prefs-hand");
        let (file, local) = (root.join("settings.jsonc"), root.join("app/local"));
        fs::create_dir_all(&root).unwrap();
        fs::write(&file, "// mine\n{\n  \"later\": 1,\n  \"grid\": false\n}\n").unwrap();
        set(&file, &local, object(json!({ "grid": true }))).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("// mine\n") && text.contains("\"later\": 1"));
        assert_eq!(entries(&file)["grid"], json!(true));
        // One that cannot be read is left as it is, and the pen in use is kept all the same
        fs::write(&file, "{").unwrap();
        assert!(set(&file, &local, object(json!({ "grid": false, "width": 2 }))).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{");
        assert_eq!(get(&file, &local), object(json!({ "width": 2 })));
        fs::remove_dir_all(&root).unwrap();
    }
}
