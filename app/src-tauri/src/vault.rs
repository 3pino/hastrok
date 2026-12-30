//! Finding an Obsidian vault and timing a search through it for memos. Nothing is written or opened.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use tauri::AppHandle;

#[derive(serde::Serialize, Default)]
pub struct Scan {
    files: u64,
    dirs: u64,
    /// Files that are Hastrok memos, conflict copies of the sync included.
    memos: u64,
    unreadable: u64,
    ms: u64,
}

fn is_memo(name: &str) -> bool {
    name.ends_with(".md") && name.contains(".hastrok.")
}

fn scan(root: &Path) -> Scan {
    let start = Instant::now();
    let mut found = Scan::default();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            found.unreadable += 1;
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            // Settings, trash and version control are not where memos are
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                found.dirs += 1;
                pending.push(entry.path());
            } else {
                found.files += 1;
                if is_memo(name) {
                    found.memos += 1;
                }
            }
        }
    }
    found.ms = start.elapsed().as_millis() as u64;
    found
}

/// The vaults that Obsidian's own settings list: the open one first, else the one used last.
#[cfg(any(desktop, test))]
fn from_obsidian_config(json: &str) -> Option<PathBuf> {
    let config: serde_json::Value = serde_json::from_str(json).ok()?;
    let vaults = config.get("vaults")?.as_object()?;
    vaults
        .values()
        .filter_map(|v| {
            let path = PathBuf::from(v.get("path")?.as_str()?);
            let open = v.get("open").and_then(|o| o.as_bool()).unwrap_or(false);
            let used = v.get("ts").and_then(|t| t.as_u64()).unwrap_or(0);
            Some(((open, used), path))
        })
        .max_by_key(|(order, _)| *order)
        .map(|(_, path)| path)
}

/// The closest directory below `root` that holds `.obsidian`.
#[cfg(any(mobile, test))]
fn search(root: &Path) -> Option<PathBuf> {
    let mut pending = std::collections::VecDeque::from([root.to_path_buf()]);
    while let Some(dir) = pending.pop_front() {
        if dir.join(".obsidian").is_dir() {
            return Some(dir);
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let hidden = name.to_str().is_some_and(|n| n.starts_with('.'));
            // `Android/` holds the data of the apps, not the user's files
            if !hidden && name != "Android" && entry.file_type().is_ok_and(|t| t.is_dir()) {
                pending.push_back(entry.path());
            }
        }
    }
    None
}

#[cfg(desktop)]
fn find(app: &AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    let config = app.path().config_dir().ok()?;
    let home = app.path().home_dir().ok()?;
    [
        config.join("obsidian/obsidian.json"),
        home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"),
    ]
    .iter()
    .find_map(|file| from_obsidian_config(&fs::read_to_string(file).ok()?))
    .filter(|path| path.is_dir())
}

#[cfg(mobile)]
fn find(_app: &AppHandle) -> Option<PathBuf> {
    search(Path::new("/storage/emulated/0"))
}

#[tauri::command(async)]
pub fn vault_find(app: AppHandle) -> Option<String> {
    find(&app).map(|path| path.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn vault_scan(path: String) -> Scan {
    scan(Path::new(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_memos_and_their_conflict_copies() {
        assert!(is_memo("note.hastrok.md"));
        assert!(is_memo(
            "note.hastrok.sync-conflict-20260101-000000-AAAAAAA.md"
        ));
        assert!(!is_memo("note.md"));
        assert!(!is_memo("hastrok.md"));
    }

    #[test]
    fn counts_files_outside_hidden_directories() {
        let root = std::env::temp_dir().join(format!("hastrok-vault-{}", std::process::id()));
        for dir in ["notes/vault/.obsidian", "notes/vault/sub"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("notes/vault/.obsidian/app.json"), "{}").unwrap();
        fs::write(root.join("notes/vault/a.md"), "").unwrap();
        fs::write(root.join("notes/vault/sub/b.hastrok.md"), "").unwrap();
        let vault = search(&root).unwrap();
        let found = scan(&vault);
        fs::remove_dir_all(&root).unwrap();
        assert!(vault.ends_with("notes/vault"));
        assert_eq!((found.files, found.dirs, found.memos), (2, 1, 1));
    }

    #[test]
    fn prefers_the_open_vault() {
        let json = r#"{"vaults":{"1":{"path":"/a","ts":9},"2":{"path":"/b","ts":1,"open":true}}}"#;
        assert_eq!(from_obsidian_config(json), Some(PathBuf::from("/b")));
    }
}
