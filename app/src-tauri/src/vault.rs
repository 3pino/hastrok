//! The folder the memos are saved in (normally an Obsidian vault): the memos and folders found in it, where new
//! memos go, and the pictures for the list, which are kept in the app's own folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    files,
    memos::{file_key, write_file, SUFFIX},
    prefs,
};

/// Where new memos go, inside the Vault, when nothing else is set.
pub const DEFAULT_NEW_MEMOS: &str = "hastrok";

/// Up to v0.0.2-beta.3 the folder for new memos was kept in the Vault. It is read there once; the file is left
/// for the devices which have an earlier version.
const VAULT_SETTINGS: &str = ".hastrok/settings.json";
const NEW_MEMO_FOLDER: &str = "newMemoFolder";

/// The settings of this device.
#[derive(Serialize, Deserialize, Default)]
struct Settings {
    folder: Option<String>,
    /// The memo that was open last.
    #[serde(default)]
    last: Option<String>,
}

#[derive(Serialize)]
pub struct MemoInfo {
    /// The path of the file.
    pub id: String,
    /// The path inside the Vault, with `/`.
    pub path: String,
    pub name: String,
    /// The folder inside the Vault, with `/`; empty for the Vault itself.
    pub folder: String,
    /// Milliseconds since 1970.
    pub updated: u64,
    pub thumb: Option<String>,
}

#[derive(Serialize)]
pub struct FolderInfo {
    /// The path inside the Vault, with `/`.
    pub path: String,
    /// Listed: it has a memo somewhere below, or nothing at all but folders.
    pub shown: bool,
    /// It has something besides memos and folders, so it cannot be renamed, moved or removed.
    pub other: bool,
}

#[derive(Serialize)]
pub struct Listing {
    /// The last changed first.
    pub memos: Vec<MemoInfo>,
    /// Every folder that is not hidden, by path.
    pub folders: Vec<FolderInfo>,
}

/// A Markdown file with `.hastrok` in its name, conflict copies of the sync included.
pub fn is_memo(name: &str) -> bool {
    !name.starts_with('.') && name.ends_with(".md") && name.contains(".hastrok.")
}

/// The hidden file a memo is written to before it takes the memo's place.
pub fn is_temporary(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|n| n.strip_suffix(".tmp"))
        .is_some_and(is_memo)
}

fn display_name(file: &str) -> String {
    match file.strip_suffix(SUFFIX) {
        Some(name) => name.into(),
        None => file
            .strip_suffix(".md")
            .unwrap_or(file)
            .replacen(".hastrok", "", 1),
    }
}

/// `path`, which is inside `root`, as it is told to the screen.
pub fn relative(root: &Path, path: &Path) -> String {
    let parts: Vec<_> = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

fn modified(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

fn settings(data: &Path) -> Settings {
    fs::read_to_string(data.join("settings.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_settings(data: &Path, settings: &Settings) -> io::Result<()> {
    let text = serde_json::to_string(settings)?;
    write_file(&data.join("settings.json"), text.as_bytes())
}

pub fn folder(data: &Path) -> Option<String> {
    settings(data).folder
}

/// The saving folder, if it is there. One that was renamed or unplugged must not be made anew by what is saved
/// after that: the screen is told `folder`.
pub fn existing_folder(data: &Path) -> Result<PathBuf, String> {
    let path = PathBuf::from(folder(data).ok_or("no folder is chosen")?);
    if path.is_dir() {
        Ok(path)
    } else {
        Err("folder".into())
    }
}

pub fn set_folder(data: &Path, path: &str) -> Result<(), String> {
    fs::read_dir(path).map_err(|e| e.to_string())?;
    let settings = Settings {
        folder: Some(path.into()),
        ..settings(data)
    };
    save_settings(data, &settings).map_err(|e| e.to_string())
}

/// The memo that was open last, if it is still there.
pub fn last(data: &Path) -> Option<String> {
    let last = settings(data).last?;
    Path::new(&last).is_file().then_some(last)
}

/// Remember the memo at `path` as the one open last. One that has no file is not remembered.
pub fn set_last(data: &Path, path: &Path) {
    if path.is_file() {
        remember_last(data, path);
    }
}

/// Like `set_last`, for a memo that was just drawn on and whose file may still be being written.
pub fn remember_last(data: &Path, path: &Path) {
    let mut settings = settings(data);
    let last = path.to_string_lossy();
    if settings.last.as_deref() == Some(&last) {
        return;
    }
    settings.last = Some(last.into_owned());
    if let Err(error) = save_settings(data, &settings) {
        eprintln!("failed to remember the last memo: {error}");
    }
}

/// The memo open last goes along when it, or a folder it is in, was renamed or moved.
pub fn moved_last(data: &Path, from: &Path, to: &Path) {
    let last = settings(data).last.map(PathBuf::from);
    if let Some(rest) = last.as_deref().and_then(|l| l.strip_prefix(from).ok()) {
        // `join` of nothing would add a separator
        let path = if rest.as_os_str().is_empty() {
            to.to_path_buf()
        } else {
            to.join(rest)
        };
        set_last(data, &path);
    }
}

fn earlier_new_memo_folder(root: &Path) -> Option<String> {
    let bytes = fs::read(root.join(VAULT_SETTINGS)).ok()?;
    let settings: Map<String, Value> = serde_json::from_slice(&bytes).ok()?;
    settings.get(NEW_MEMO_FOLDER)?.as_str().map(str::to_owned)
}

/// The folder new memos go to, inside the Vault; empty for the Vault itself. It need not exist. `settings` is the
/// app's file of settings.
pub fn new_memo_folder(settings: &Path, root: &Path) -> String {
    let inside = |folder: &String| files::resolve(root, folder).is_ok();
    match prefs::entries(settings).get(NEW_MEMO_FOLDER) {
        Some(set) => set.as_str().map(str::to_owned).filter(inside),
        None => earlier_new_memo_folder(root)
            .filter(inside)
            .inspect(|earlier| {
                let value = earlier.as_str().into();
                if let Err(error) = prefs::set_setting(settings, NEW_MEMO_FOLDER, &value) {
                    eprintln!("failed to take over the folder for new memos: {error}");
                }
            }),
    }
    .unwrap_or_else(|| DEFAULT_NEW_MEMOS.into())
}

pub fn set_new_memo_folder(settings: &Path, folder: &str) -> Result<(), String> {
    prefs::set_setting(settings, NEW_MEMO_FOLDER, &folder.into())
}

/// The folder for new memos goes along when it, or a folder it is in, was renamed or moved. `from` and `to` are
/// paths inside the Vault.
pub fn moved_new_memo_folder(settings: &Path, root: &Path, from: &str, to: &str) {
    let chosen = new_memo_folder(settings, root);
    let moved = if chosen == from {
        Some(to.to_owned())
    } else {
        chosen
            .strip_prefix(&format!("{from}/"))
            .map(|rest| format!("{to}/{rest}"))
    };
    if let Some(folder) = moved {
        // The move is done; new memos would only go to the old place again
        if let Err(error) = set_new_memo_folder(settings, &folder) {
            eprintln!("failed to save the folder for new memos: {error}");
        }
    }
}

fn thumb_path(cache: &Path, id: &str) -> PathBuf {
    cache.join("thumbs").join(file_key(id))
}

/// The first line of a picture's file names the version of the memo it shows.
fn stamp(metadata: &fs::Metadata) -> String {
    format!("{} {}", modified(metadata), metadata.len())
}

fn thumb(cache: &Path, id: &str, metadata: &fs::Metadata) -> Option<String> {
    let text = fs::read_to_string(thumb_path(cache, id)).ok()?;
    let (of, picture) = text.split_once('\n')?;
    (of == stamp(metadata)).then(|| picture.to_owned())
}

pub fn save_thumb(cache: &Path, id: &str, picture: &str) -> Result<(), String> {
    let metadata = fs::metadata(id).map_err(|e| e.to_string())?;
    let path = thumb_path(cache, id);
    fs::create_dir_all(cache.join("thumbs")).map_err(|e| e.to_string())?;
    fs::write(path, format!("{}\n{picture}", stamp(&metadata))).map_err(|e| e.to_string())
}

/// Put what is in `dir` into the listing. Returns whether there is a memo below it, and whether there is
/// anything that is neither a memo nor a folder.
fn walk(cache: &Path, root: &Path, dir: &Path, listing: &mut Listing) -> (bool, bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (false, true);
    };
    let (mut memo, mut other) = (false, false);
    for entry in entries.flatten() {
        let file = entry.file_name();
        let (Some(file), Ok(kind)) = (file.to_str(), entry.file_type()) else {
            other = true;
            continue;
        };
        // A link is never moved or removed: what it points to may be anywhere
        other |= kind.is_symlink();
        // Settings, trash and version control are not where memos are
        if file.starts_with('.') {
            other |= !is_temporary(file);
        } else if kind.is_dir() {
            let (memo_below, other_below) = walk(cache, root, &entry.path(), listing);
            listing.folders.push(FolderInfo {
                path: relative(root, &entry.path()),
                shown: memo_below || !other_below,
                other: other_below,
            });
            memo |= memo_below;
            other |= other_below;
        } else if is_memo(file) {
            // Of what a link points to, as when its picture is saved
            let Ok(metadata) = fs::metadata(entry.path()) else {
                continue;
            };
            let id = entry.path().to_string_lossy().into_owned();
            listing.memos.push(MemoInfo {
                path: relative(root, &entry.path()),
                name: display_name(file),
                folder: relative(root, dir),
                updated: modified(&metadata),
                thumb: thumb(cache, &id, &metadata),
                id,
            });
            memo = true;
        } else {
            other = true;
        }
    }
    (memo, other)
}

pub fn list(cache: &Path, root: &Path) -> io::Result<Listing> {
    // The folder itself must be readable; one inside it that is not is passed over
    fs::read_dir(root)?;
    let mut listing = Listing {
        memos: Vec::new(),
        folders: Vec::new(),
    };
    walk(cache, root, root, &mut listing);
    listing
        .memos
        .sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
    listing.folders.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(listing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::temporary;

    #[test]
    fn knows_memos_and_their_conflict_copies() {
        assert!(is_memo("note.hastrok.md"));
        assert!(is_memo(
            "note.hastrok.sync-conflict-20260101-000000-AAAAAAA.md"
        ));
        assert!(!is_memo("note.md"));
        assert!(!is_memo("hastrok.md"));
        assert!(!is_memo(".note.hastrok.md.tmp"));
        assert!(is_temporary(".note.hastrok.md.tmp"));
        assert!(!is_temporary(".note.md.tmp"));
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
        assert_eq!(existing_folder(&data).unwrap(), vault);
        let memos = list(&data, &vault).unwrap().memos;
        assert_eq!(memos.len(), 1);
        assert_eq!(
            (
                memos[0].name.as_str(),
                memos[0].folder.as_str(),
                memos[0].path.as_str()
            ),
            ("a", "sub", "sub/a.hastrok.md")
        );
        assert_eq!(memos[0].thumb, None);
        save_thumb(&data, &memos[0].id, "data:x").unwrap();
        assert_eq!(
            list(&data, &vault).unwrap().memos[0].thumb.as_deref(),
            Some("data:x")
        );
        // A picture of an older version of the memo is not shown
        fs::write(&memos[0].id, "changed").unwrap();
        assert_eq!(list(&data, &vault).unwrap().memos[0].thumb, None);
        assert!(list(&data, &root.join("missing")).is_err());
        fs::rename(&vault, root.join("renamed")).unwrap();
        assert_eq!(existing_folder(&data).unwrap_err(), "folder");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remembers_the_memo_open_last() {
        let dir = temporary("last");
        let data = dir.join("data");
        // What an earlier version wrote
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("settings.json"), r#"{"folder":"f"}"#).unwrap();
        assert_eq!(last(&data), None);
        // A part at a time, so that Windows writes them with its own separator only
        let memo = dir.join("a").join("m.hastrok.md");
        set_last(&data, &memo);
        assert_eq!(last(&data), None);
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(&memo, "x").unwrap();
        set_last(&data, &memo);
        assert_eq!(last(&data), Some(memo.to_string_lossy().into_owned()));
        fs::rename(dir.join("a"), dir.join("b")).unwrap();
        assert_eq!(last(&data), None);
        moved_last(&data, &dir.join("a"), &dir.join("b"));
        let moved = dir.join("b").join("m.hastrok.md");
        assert_eq!(last(&data), Some(moved.to_string_lossy().into_owned()));
        fs::rename(&moved, dir.join("c.hastrok.md")).unwrap();
        moved_last(&data, &moved, &dir.join("c.hastrok.md"));
        assert!(last(&data).unwrap().ends_with("c.hastrok.md"));
        assert_eq!(folder(&data).as_deref(), Some("f"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lists_folders_with_memos_and_empty_ones() {
        let vault = temporary("folders");
        for dir in [
            "memos/inner",
            "empty/inner",
            "notes",
            "mixed/deep",
            ".obsidian",
        ] {
            fs::create_dir_all(vault.join(dir)).unwrap();
        }
        fs::write(vault.join("memos/inner/a.hastrok.md"), "x").unwrap();
        fs::write(vault.join("notes/note.md"), "x").unwrap();
        fs::write(vault.join("mixed/note.md"), "x").unwrap();
        fs::write(vault.join("mixed/deep/b.hastrok.md"), "x").unwrap();
        let folders: Vec<(String, bool, bool)> = list(&vault, &vault)
            .unwrap()
            .folders
            .into_iter()
            .map(|f| (f.path, f.shown, f.other))
            .collect();
        let expected = [
            ("empty", true, false),
            ("empty/inner", true, false),
            ("memos", true, false),
            ("memos/inner", true, false),
            ("mixed", true, true),
            ("mixed/deep", true, false),
            ("notes", false, true),
        ];
        assert_eq!(folders, expected.map(|(p, s, o)| (p.to_string(), s, o)));
        fs::remove_dir_all(&vault).unwrap();
    }

    #[test]
    fn keeps_the_folder_for_new_memos_in_the_settings() {
        let root = temporary("setting");
        let (vault, settings) = (root.join("vault"), root.join("app/settings.jsonc"));
        fs::create_dir_all(&vault).unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "hastrok");
        set_new_memo_folder(&settings, "手書き/メモ").unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "手書き/メモ");
        set_new_memo_folder(&settings, "").unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "");
        // A folder outside the Vault is not taken
        set_new_memo_folder(&settings, "../out").unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "hastrok");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn moves_the_folder_for_new_memos_along() {
        let root = temporary("along");
        let settings = root.join("settings.jsonc");
        moved_new_memo_folder(&settings, &root, "other", "x");
        assert_eq!(new_memo_folder(&settings, &root), "hastrok");
        moved_new_memo_folder(&settings, &root, "hastrok", "メモ");
        assert_eq!(new_memo_folder(&settings, &root), "メモ");
        moved_new_memo_folder(&settings, &root, "メモ", "f/メモ");
        assert_eq!(new_memo_folder(&settings, &root), "f/メモ");
        moved_new_memo_folder(&settings, &root, "f", "g");
        assert_eq!(new_memo_folder(&settings, &root), "g/メモ");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn takes_the_folder_for_new_memos_over_from_the_vault() {
        let root = temporary("earlier");
        let (vault, settings) = (root.join("vault"), root.join("app/settings.jsonc"));
        let earlier = vault.join(VAULT_SETTINGS);
        fs::create_dir_all(earlier.parent().unwrap()).unwrap();
        fs::write(&earlier, r#"{"newMemoFolder":"a/b"}"#).unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "a/b");
        // The settings have it from then on; the file in the Vault stays as it was
        fs::write(&earlier, r#"{"newMemoFolder":"c"}"#).unwrap();
        assert_eq!(new_memo_folder(&settings, &vault), "a/b");
        set_new_memo_folder(&settings, "d").unwrap();
        assert_eq!(
            fs::read_to_string(&earlier).unwrap(),
            r#"{"newMemoFolder":"c"}"#
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
