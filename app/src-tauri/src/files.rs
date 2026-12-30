//! Making, renaming, moving and removing memos and folders of the Vault. Only memos are ever touched: a folder is
//! changed only when nothing but memos is in it, so that no other note is moved or removed with it.

use std::{
    fmt, fs, io,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::{
    memos::{Store, SUFFIX},
    vault::{is_memo, is_temporary, new_memo_folder, relative, set_new_memo_folder},
};

/// Where Obsidian keeps what was removed, when it is set to keep it inside the Vault.
const TRASH: &str = ".trash";

/// Why nothing was done. The screen is told the word for it.
#[derive(Debug)]
pub enum Refused {
    /// Something of that name is there.
    Exists,
    /// Not a name a file or folder can have on every device, or not a place to move to.
    Name,
    /// There is something besides memos in it.
    Other,
    /// A memo in it has lines that are not in its file yet.
    Unsaved,
    Failed(io::Error),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Exists => f.write_str("exists"),
            Refused::Name => f.write_str("name"),
            Refused::Other => f.write_str("other"),
            Refused::Unsaved => f.write_str("unsaved"),
            Refused::Failed(e) => write!(f, "{e}"),
        }
    }
}

impl From<io::Error> for Refused {
    fn from(error: io::Error) -> Self {
        Refused::Failed(error)
    }
}

/// `path` ("" for the Vault itself, with `/`) inside `root`: nothing hidden, nothing outside.
pub fn resolve(root: &Path, path: &str) -> Result<PathBuf, Refused> {
    let mut found = root.to_path_buf();
    if path.is_empty() {
        return Ok(found);
    }
    for part in path.split('/') {
        let mut components = Path::new(part).components();
        let plain = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(_)), None)
        );
        if !plain || part.starts_with('.') {
            return Err(Refused::Name);
        }
        found.push(part);
    }
    Ok(found)
}

/// Whether a file or folder can be called `name` on Windows, Android and Linux, and linked to in Obsidian.
fn check_name(name: &str) -> Result<(), Refused> {
    const NOT_IN_NAMES: &str = "\\/:*?\"<>|#^[]";
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    let device = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    // A file system takes 255 bytes, and the memo's ending and its temporary file need some of them
    if name.is_empty()
        || name.len() > 200
        || device
        || name.starts_with(['.', ' '])
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || NOT_IN_NAMES.contains(c))
    {
        return Err(Refused::Name);
    }
    Ok(())
}

/// Whether `dir` has something called `name`, other than `but`. Case is not told apart, as Windows and Android
/// do not.
fn taken(dir: &Path, name: &str, but: &Path) -> io::Result<bool> {
    let name = name.to_lowercase();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().to_lowercase() == name && entry.path() != but {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether nothing but memos and folders of memos is in `dir`. What cannot be looked into counts as something else.
fn only_memos(dir: &Path) -> bool {
    let Ok(mut entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.all(|entry| {
        let Ok(entry) = entry else {
            return false;
        };
        let (Some(name), Ok(kind)) = (
            entry.file_name().to_str().map(str::to_owned),
            entry.file_type(),
        ) else {
            return false;
        };
        if kind.is_dir() {
            !name.starts_with('.') && only_memos(&entry.path())
        } else {
            kind.is_file() && (is_memo(&name) || is_temporary(&name))
        }
    })
}

/// The memo or folder of memos at `path`, and whether it is a folder.
fn item(root: &Path, path: &str) -> Result<(PathBuf, bool), Refused> {
    if path.is_empty() {
        return Err(Refused::Name);
    }
    let found = resolve(root, path)?;
    // Of the link itself: what it points to may be anywhere
    let kind = fs::symlink_metadata(&found)?.file_type();
    let folder = kind.is_dir();
    let touchable = if folder {
        only_memos(&found)
    } else {
        kind.is_file()
            && found
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_memo)
    };
    if !touchable {
        return Err(Refused::Other);
    }
    Ok((found, folder))
}

/// Make a folder called `name` in `parent`. Returns its path.
pub fn new_folder(root: &Path, parent: &str, name: &str) -> Result<String, Refused> {
    let dir = resolve(root, parent)?;
    check_name(name)?;
    // The folder for new memos may not be there yet
    fs::create_dir_all(&dir)?;
    if taken(&dir, name, Path::new(""))? {
        return Err(Refused::Exists);
    }
    let path = dir.join(name);
    fs::create_dir(&path)?;
    Ok(relative(root, &path))
}

/// Move `from` to `to`, both inside `root`. The folder for new memos goes along when it is moved.
fn relocate(root: &Path, store: &Arc<Store>, from: &Path, to: &Path) -> Result<String, Refused> {
    if !store.release(from) {
        return Err(Refused::Unsaved);
    }
    let chosen = new_memo_folder(root);
    fs::rename(from, to)?;
    let (old, new) = (relative(root, from), relative(root, to));
    let moved = if chosen == old {
        Some(new.clone())
    } else {
        chosen
            .strip_prefix(&format!("{old}/"))
            .map(|rest| format!("{new}/{rest}"))
    };
    if let Some(folder) = moved {
        // The move is done; new memos would only go to the old place again
        if let Err(error) = set_new_memo_folder(root, &folder) {
            eprintln!("failed to save the folder for new memos: {error}");
        }
    }
    Ok(new)
}

/// Give the memo or folder at `path` the name `name`. Returns its new path.
pub fn rename(root: &Path, store: &Arc<Store>, path: &str, name: &str) -> Result<String, Refused> {
    let (from, folder) = item(root, path)?;
    check_name(name)?;
    let file = if folder {
        name.to_owned()
    } else {
        format!("{name}{SUFFIX}")
    };
    let dir = from.parent().ok_or(Refused::Name)?;
    if taken(dir, &file, &from)? {
        return Err(Refused::Exists);
    }
    relocate(root, store, &from, &dir.join(file))
}

/// Move the memo or folder at `path` into the folder `into`. Returns its new path.
pub fn move_into(
    root: &Path,
    store: &Arc<Store>,
    path: &str,
    into: &str,
) -> Result<String, Refused> {
    let (from, _) = item(root, path)?;
    let dir = resolve(root, into)?;
    if from.parent() == Some(&dir) {
        return Ok(path.into());
    }
    // A folder cannot go into itself
    if dir.starts_with(&from) {
        return Err(Refused::Name);
    }
    if !dir.is_dir() {
        return Err(Refused::Failed(io::ErrorKind::NotFound.into()));
    }
    let name = from
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Refused::Name)?;
    if taken(&dir, name, &from)? {
        return Err(Refused::Exists);
    }
    relocate(root, store, &from, &dir.join(name))
}

/// Move the memo or folder at `path` to the Vault's trash.
pub fn remove(root: &Path, store: &Arc<Store>, path: &str) -> Result<(), Refused> {
    let (from, folder) = item(root, path)?;
    if !store.release(&from) {
        return Err(Refused::Unsaved);
    }
    let trash = root.join(TRASH);
    fs::create_dir_all(&trash)?;
    let name = from
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Refused::Name)?;
    // What was removed before keeps its name: the number goes before the ending
    let (stem, ending) = match [SUFFIX, ".md"].iter().find(|e| name.ends_with(*e)) {
        Some(ending) if !folder => name.split_at(name.len() - ending.len()),
        _ => (name, ""),
    };
    let mut free = name.to_owned();
    let mut n = 1;
    while taken(&trash, &free, Path::new(""))? {
        free = format!("{stem} {n}{ending}");
        n += 1;
    }
    fs::rename(&from, trash.join(free))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::temporary;

    fn vault(name: &str, files: &[&str]) -> (PathBuf, Arc<Store>) {
        let root = temporary(name);
        let vault = root.join("vault");
        fs::create_dir_all(&vault).unwrap();
        for file in files {
            let path = vault.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, *file).unwrap();
        }
        let store = Store::new(root.join("journal"), |_| {});
        (vault, store)
    }

    fn read(vault: &Path, file: &str) -> String {
        fs::read_to_string(vault.join(file)).unwrap()
    }

    #[test]
    fn stays_inside_the_vault() {
        let root = Path::new("/vault");
        assert_eq!(resolve(root, "").unwrap(), root);
        assert_eq!(resolve(root, "a/b").unwrap(), root.join("a/b"));
        for path in ["..", "a/../..", ".obsidian", "a//b", "/etc"] {
            assert!(resolve(root, path).is_err(), "{path}");
        }
    }

    #[test]
    fn takes_only_names_every_device_can_use() {
        for name in ["メモ", "a b", "2026-12-30 120000", "con1x", "v1.2"] {
            assert!(check_name(name).is_ok(), "{name}");
        }
        for name in [
            "", "a/b", "a:b", "[x]", "#1", ".a", "a.", "a ", "CON", "com1.txt", "a\nb",
        ] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn renames_and_moves_memos() {
        let (vault, store) = vault(
            "rename",
            &["a.hastrok.md", "b.hastrok.md", "sub/c.hastrok.md"],
        );
        assert!(matches!(
            rename(&vault, &store, "a.hastrok.md", "B"),
            Err(Refused::Exists)
        ));
        assert_eq!(
            rename(&vault, &store, "a.hastrok.md", "A").unwrap(),
            "A.hastrok.md"
        );
        assert_eq!(
            move_into(&vault, &store, "A.hastrok.md", "sub").unwrap(),
            "sub/A.hastrok.md"
        );
        assert_eq!(read(&vault, "sub/A.hastrok.md"), "a.hastrok.md");
        assert!(matches!(
            move_into(&vault, &store, "sub", "sub"),
            Err(Refused::Name)
        ));
        fs::remove_dir_all(vault.parent().unwrap()).unwrap();
    }

    #[test]
    fn never_touches_other_files() {
        let (vault, store) = vault(
            "other",
            &[
                "note.md",
                "mixed/a.hastrok.md",
                "mixed/deep/note.md",
                "hidden/.keep",
                "hidden/a.hastrok.md",
                "to/x.md",
            ],
        );
        for path in ["note.md", "mixed", "mixed/deep", "hidden"] {
            assert!(
                matches!(rename(&vault, &store, path, "new"), Err(Refused::Other)),
                "{path}"
            );
            assert!(
                matches!(move_into(&vault, &store, path, "to"), Err(Refused::Other)),
                "{path}"
            );
            assert!(
                matches!(remove(&vault, &store, path), Err(Refused::Other)),
                "{path}"
            );
        }
        for file in [
            "note.md",
            "mixed/a.hastrok.md",
            "mixed/deep/note.md",
            "hidden/.keep",
        ] {
            assert_eq!(read(&vault, file), file);
        }
        // A memo beside other files can still be moved
        move_into(&vault, &store, "mixed/a.hastrok.md", "to").unwrap();
        assert_eq!(read(&vault, "mixed/deep/note.md"), "mixed/deep/note.md");
        fs::remove_dir_all(vault.parent().unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links() {
        let (vault, store) = vault("linked", &["real/a.hastrok.md", "folder/b.hastrok.md"]);
        std::os::unix::fs::symlink(vault.join("real"), vault.join("folder/link")).unwrap();
        std::os::unix::fs::symlink(vault.join("real"), vault.join("alone")).unwrap();
        assert!(remove(&vault, &store, "folder").is_err());
        assert!(remove(&vault, &store, "alone").is_err());
        assert_eq!(read(&vault, "real/a.hastrok.md"), "real/a.hastrok.md");
        fs::remove_dir_all(vault.parent().unwrap()).unwrap();
    }

    #[test]
    fn removes_to_the_trash_without_writing_over() {
        let (vault, store) = vault(
            "trash",
            &["a.hastrok.md", "f/a.hastrok.md", "f/g/b.hastrok.md"],
        );
        remove(&vault, &store, "a.hastrok.md").unwrap();
        remove(&vault, &store, "f/a.hastrok.md").unwrap();
        remove(&vault, &store, "f").unwrap();
        assert_eq!(read(&vault, ".trash/a.hastrok.md"), "a.hastrok.md");
        assert_eq!(read(&vault, ".trash/a 1.hastrok.md"), "f/a.hastrok.md");
        assert_eq!(read(&vault, ".trash/f/g/b.hastrok.md"), "f/g/b.hastrok.md");
        assert!(!vault.join("f").exists());
        fs::remove_dir_all(vault.parent().unwrap()).unwrap();
    }

    #[test]
    fn makes_folders_and_keeps_the_folder_for_new_memos() {
        let (vault, store) = vault("new-folder", &["hastrok/a.hastrok.md"]);
        assert_eq!(new_folder(&vault, "", "f").unwrap(), "f");
        assert!(matches!(new_folder(&vault, "", "F"), Err(Refused::Exists)));
        assert_eq!(rename(&vault, &store, "hastrok", "メモ").unwrap(), "メモ");
        assert_eq!(new_memo_folder(&vault), "メモ");
        assert_eq!(move_into(&vault, &store, "メモ", "f").unwrap(), "f/メモ");
        assert_eq!(new_memo_folder(&vault), "f/メモ");
        rename(&vault, &store, "f", "g").unwrap();
        assert_eq!(new_memo_folder(&vault), "g/メモ");
        fs::remove_dir_all(vault.parent().unwrap()).unwrap();
    }
}
