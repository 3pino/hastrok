//! The folder the memos are saved in (normally an Obsidian vault), the memos found in it, and the pictures
//! for the list, which are kept in the app's own folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};

use crate::memos::file_key;

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    folder: Option<String>,
}

#[derive(Serialize)]
pub struct MemoInfo {
    /// The path of the file.
    pub id: String,
    pub name: String,
    /// The folder inside the saving folder, empty for the folder itself.
    pub folder: String,
    /// Milliseconds since 1970.
    pub updated: u64,
    pub thumb: Option<String>,
}

#[derive(Serialize)]
pub struct Browse {
    path: String,
    parent: Option<String>,
    folders: Vec<String>,
}

/// A Markdown file with `.hastrok` in its name, conflict copies of the sync included.
fn is_memo(name: &str) -> bool {
    !name.starts_with('.') && name.ends_with(".md") && name.contains(".hastrok.")
}

fn display_name(file: &str) -> String {
    let name = file.strip_suffix(".md").unwrap_or(file);
    name.replacen(".hastrok", "", 1)
}

fn modified(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The folders inside `path` that the user sees, by name.
fn folders(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = fs::read_dir(path)?
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    found.sort();
    Ok(found)
}

pub fn folder(data: &Path) -> Option<String> {
    let text = fs::read_to_string(data.join("settings.json")).ok()?;
    serde_json::from_str::<Settings>(&text).ok()?.folder
}

pub fn set_folder(data: &Path, path: &str) -> Result<(), String> {
    fs::read_dir(path).map_err(|e| e.to_string())?;
    let settings = Settings {
        folder: Some(path.into()),
    };
    let text = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    fs::create_dir_all(data).map_err(|e| e.to_string())?;
    fs::write(data.join("settings.json"), text).map_err(|e| e.to_string())
}

fn thumb_path(data: &Path, id: &str) -> PathBuf {
    data.join("thumbs").join(file_key(id))
}

/// The first line of a picture's file names the version of the memo it shows.
fn stamp(metadata: &fs::Metadata) -> String {
    format!("{} {}", modified(metadata), metadata.len())
}

fn thumb(data: &Path, id: &str, metadata: &fs::Metadata) -> Option<String> {
    let text = fs::read_to_string(thumb_path(data, id)).ok()?;
    let (of, picture) = text.split_once('\n')?;
    (of == stamp(metadata)).then(|| picture.to_owned())
}

pub fn save_thumb(data: &Path, id: &str, picture: &str) -> Result<(), String> {
    let metadata = fs::metadata(id).map_err(|e| e.to_string())?;
    let path = thumb_path(data, id);
    fs::create_dir_all(data.join("thumbs")).map_err(|e| e.to_string())?;
    fs::write(path, format!("{}\n{picture}", stamp(&metadata))).map_err(|e| e.to_string())
}

/// Every memo under `root`, the last changed first.
pub fn list(data: &Path, root: &Path) -> io::Result<Vec<MemoInfo>> {
    let mut memos = Vec::new();
    // The folder itself must be readable; one inside it that is not is passed over
    fs::read_dir(root)?;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name();
            let Some(file) = file.to_str() else {
                continue;
            };
            // Settings, trash and version control are not where memos are
            if file.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if is_memo(file) {
                // Of what a link points to, as when its picture is saved
                let Ok(metadata) = fs::metadata(entry.path()) else {
                    continue;
                };
                let id = entry.path().to_string_lossy().into_owned();
                memos.push(MemoInfo {
                    name: display_name(file),
                    folder: dir
                        .strip_prefix(root)
                        .unwrap_or(&dir)
                        .to_string_lossy()
                        .into_owned(),
                    updated: modified(&metadata),
                    thumb: thumb(data, &id, &metadata),
                    id,
                });
            }
        }
    }
    memos.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
    Ok(memos)
}

/// The vaults that Obsidian's own settings list: the open one first, then by when they were used.
#[cfg(any(desktop, test))]
fn from_obsidian_config(json: &str) -> Vec<PathBuf> {
    let Ok(config) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut vaults: Vec<((bool, u64), PathBuf)> = config
        .get("vaults")
        .and_then(|v| v.as_object())
        .into_iter()
        .flat_map(|v| v.values())
        .filter_map(|v| {
            let path = PathBuf::from(v.get("path")?.as_str()?);
            let open = v.get("open").and_then(|o| o.as_bool()).unwrap_or(false);
            let used = v.get("ts").and_then(|t| t.as_u64()).unwrap_or(0);
            Some(((open, used), path))
        })
        .collect();
    vaults.sort_by_key(|(order, _)| std::cmp::Reverse(*order));
    vaults.into_iter().map(|(_, path)| path).collect()
}

/// The folders below `root` that hold `.obsidian`.
#[cfg(any(mobile, test))]
fn search(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if dir.join(".obsidian").is_dir() {
            found.push(dir);
            continue;
        }
        // `Android/` holds the data of the apps, not the user's files
        pending.extend(
            folders(&dir)
                .unwrap_or_default()
                .into_iter()
                .filter(|p| p.file_name().is_none_or(|n| n != "Android")),
        );
    }
    found.sort();
    found
}

/// The shared storage, where a folder is chosen on Android.
#[cfg(mobile)]
const STORAGE: &str = "/storage/emulated/0";

#[cfg(desktop)]
pub fn vaults(app: &tauri::AppHandle) -> Vec<String> {
    use tauri::Manager;
    let (Ok(config), Ok(home)) = (app.path().config_dir(), app.path().home_dir()) else {
        return Vec::new();
    };
    [
        config.join("obsidian/obsidian.json"),
        home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"),
    ]
    .iter()
    .filter_map(|file| fs::read_to_string(file).ok())
    .flat_map(|json| from_obsidian_config(&json))
    .filter(|path| path.is_dir())
    .map(|path| path.to_string_lossy().into_owned())
    .collect()
}

#[cfg(mobile)]
pub fn vaults(_app: &tauri::AppHandle) -> Vec<String> {
    search(Path::new(STORAGE))
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

/// What is inside `path`, or inside the shared storage, for choosing a folder.
pub fn browse(path: Option<&str>) -> Result<Browse, String> {
    #[cfg(mobile)]
    let top = Path::new(STORAGE);
    #[cfg(desktop)]
    let top = Path::new("/");
    let path = path.map_or(top, Path::new);
    Ok(Browse {
        path: path.to_string_lossy().into_owned(),
        parent: path
            .parent()
            .filter(|_| path != top)
            .map(|p| p.to_string_lossy().into_owned()),
        folders: folders(path)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("hastrok-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn knows_memos_and_their_conflict_copies() {
        assert!(is_memo("note.hastrok.md"));
        assert!(is_memo(
            "note.hastrok.sync-conflict-20260101-000000-AAAAAAA.md"
        ));
        assert!(!is_memo("note.md"));
        assert!(!is_memo("hastrok.md"));
        assert!(!is_memo(".note.hastrok.md.tmp"));
        assert_eq!(display_name("note.hastrok.md"), "note");
    }

    #[test]
    fn lists_the_memos_with_their_pictures() {
        let root = temporary("list");
        let vault = root.join("vault");
        let data = root.join("data");
        for dir in ["sub", ".trash"] {
            fs::create_dir_all(vault.join(dir)).unwrap();
            fs::write(vault.join(dir).join("a.hastrok.md"), "x").unwrap();
        }
        fs::write(vault.join("other.md"), "x").unwrap();
        set_folder(&data, &vault.to_string_lossy()).unwrap();
        assert_eq!(folder(&data), Some(vault.to_string_lossy().into_owned()));
        let memos = list(&data, &vault).unwrap();
        assert_eq!(memos.len(), 1);
        assert_eq!(
            (memos[0].name.as_str(), memos[0].folder.as_str()),
            ("a", "sub")
        );
        assert_eq!(memos[0].thumb, None);
        save_thumb(&data, &memos[0].id, "data:x").unwrap();
        assert_eq!(
            list(&data, &vault).unwrap()[0].thumb.as_deref(),
            Some("data:x")
        );
        // A picture of an older version of the memo is not shown
        fs::write(&memos[0].id, "changed").unwrap();
        assert_eq!(list(&data, &vault).unwrap()[0].thumb, None);
        assert!(list(&data, &root.join("missing")).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn finds_the_vaults() {
        let root = temporary("vaults");
        for dir in ["a/.obsidian", "b/c/.obsidian", "Android/x/.obsidian"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        assert_eq!(search(&root), [root.join("a"), root.join("b/c")]);
        fs::remove_dir_all(&root).unwrap();
        let json = r#"{"vaults":{"1":{"path":"/a","ts":9},"2":{"path":"/b","ts":1,"open":true}}}"#;
        assert_eq!(
            from_obsidian_config(json),
            [PathBuf::from("/b"), PathBuf::from("/a")]
        );
    }
}
