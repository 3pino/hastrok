//! The memos of the prototype, kept in the app's own data directory (not in a vault).
//! `<id>.json` holds the lines as last saved whole, `<id>.log` the changes since (one in each line), so that
//! saving a line does not write the whole memo. `<id>.thumb` is the picture for the list.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use tauri::{AppHandle, Manager};

#[derive(serde::Serialize)]
pub struct MemoInfo {
    id: String,
    thumb: Option<String>,
    /// Milliseconds since 1970.
    updated: u64,
}

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("memos");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// An id becomes a file name, so it may not hold a path.
fn check_id(id: &str) -> Result<(), String> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(())
        .ok_or_else(|| format!("invalid memo id: {id:?}"))
}

/// Write through a temporary file, so that the app being killed leaves the old content.
fn replace(path: &Path, data: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, data)?;
    fs::rename(&temporary, path)
}

fn list(dir: &Path) -> io::Result<Vec<MemoInfo>> {
    let mut memos = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let changed = |path: &Path| -> io::Result<u64> {
            let time = fs::metadata(path)?.modified()?;
            Ok(time
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64))
        };
        let updated = changed(&path)?.max(changed(&path.with_extension("log")).unwrap_or(0));
        memos.push(MemoInfo {
            id: id.to_owned(),
            thumb: fs::read_to_string(path.with_extension("thumb")).ok(),
            updated,
        });
    }
    memos.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
    Ok(memos)
}

#[tauri::command(async)]
pub fn memos_list(app: AppHandle) -> Result<Vec<MemoInfo>, String> {
    list(&dir(&app)?).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct MemoData {
    base: String,
    log: String,
}

#[tauri::command(async)]
pub fn memo_load(app: AppHandle, id: String) -> Result<MemoData, String> {
    check_id(&id)?;
    let path = dir(&app)?.join(format!("{id}.json"));
    Ok(MemoData {
        base: fs::read_to_string(&path).map_err(|e| e.to_string())?,
        log: fs::read_to_string(path.with_extension("log")).unwrap_or_default(),
    })
}

/// Put `changes` at the end of the log. Each starts on a new line, so that one cut off does not spoil the next.
fn append(path: &Path, changes: &str) -> io::Result<()> {
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    log.write_all(format!("\n{changes}").as_bytes())
}

#[tauri::command(async)]
pub fn memo_save(
    app: AppHandle,
    id: String,
    data: String,
    thumb: Option<String>,
) -> Result<(), String> {
    check_id(&id)?;
    let dir = dir(&app)?;
    replace(&dir.join(format!("{id}.json")), &data).map_err(|e| e.to_string())?;
    // The whole memo holds what the log had; if the app ends before this, the log is applied to it again,
    // which changes nothing
    match fs::remove_file(dir.join(format!("{id}.log"))) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    if let Some(thumb) = thumb {
        replace(&dir.join(format!("{id}.thumb")), &thumb).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn memo_append(
    app: AppHandle,
    id: String,
    changes: Option<String>,
    thumb: Option<String>,
) -> Result<(), String> {
    check_id(&id)?;
    let dir = dir(&app)?;
    if let Some(changes) = changes {
        append(&dir.join(format!("{id}.log")), &changes).map_err(|e| e.to_string())?;
    }
    if let Some(thumb) = thumb {
        replace(&dir.join(format!("{id}.thumb")), &thumb).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ids_that_are_paths() {
        assert!(check_id("20260101-1").is_ok());
        assert!(check_id("../x").is_err());
        assert!(check_id("a/b").is_err());
        assert!(check_id("").is_err());
    }

    #[test]
    fn lists_the_saved_memos_with_their_pictures() {
        let dir = std::env::temp_dir().join(format!("hastrok-store-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        replace(&dir.join("a.json"), "{}").unwrap();
        replace(&dir.join("a.thumb"), "data:image/png;base64,").unwrap();
        replace(&dir.join("b.json"), "{}").unwrap();
        append(&dir.join("b.log"), "{}").unwrap();
        append(&dir.join("b.log"), "{}").unwrap();
        assert_eq!(fs::read_to_string(dir.join("b.log")).unwrap(), "\n{}\n{}");
        let memos = list(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(memos.len(), 2);
        let a = memos.iter().find(|m| m.id == "a").unwrap();
        assert!(a.thumb.is_some());
    }
}
