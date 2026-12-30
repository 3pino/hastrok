//! Watching the folder on the screen, or the one of the open memo, so that what the sync and other programs put
//! there is shown without being asked for.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use notify::{
    event::{AccessKind, AccessMode},
    Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};

#[derive(Default)]
pub struct Watch(Mutex<Option<RecommendedWatcher>>);

/// Reading a file is an event too; only what changes something counts.
fn changes(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_)
            | EventKind::Modify(_)
            | EventKind::Remove(_)
            | EventKind::Access(AccessKind::Close(AccessMode::Write))
    )
}

/// A path as it is compared: Windows reports names as they are on the disk, which may differ in case from how
/// a folder was asked for.
fn compared(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_string_lossy().to_lowercase().into()
    } else {
        path.into()
    }
}

/// Whether a change at `path` is one in `dir` itself, or of `dir` or a folder above it.
fn about(path: &Path, dir: &Path) -> bool {
    let (path, dir) = (compared(path), compared(dir));
    path.parent() == Some(&dir) || dir.starts_with(&path)
}

impl Watch {
    /// Instead of what was watched, tell of the changes in a folder itself, not in folders below it; `None` for
    /// nothing. The first path is the saving folder, the second the folder in it.
    pub fn set(
        &self,
        folder: Option<(&Path, &Path)>,
        changed: impl Fn(&[PathBuf]) + Send + 'static,
    ) -> notify::Result<()> {
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *current = None;
        let Some((root, dir)) = folder else {
            return Ok(());
        };
        let shown = dir.to_owned();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if let Ok(event) = event {
                if changes(&event.kind) {
                    let paths: Vec<PathBuf> = event
                        .paths
                        .into_iter()
                        .filter(|path| about(path, &shown))
                        .collect();
                    if !paths.is_empty() {
                        changed(&paths);
                    }
                }
            }
        })?;
        // Windows does not rename a folder while something below it is open, and watching opens it. So it is the
        // saving folder that is watched there: the folders in it can then be renamed by others
        if cfg!(windows) && dir.starts_with(root) {
            watcher.watch(root, RecursiveMode::Recursive)?;
        } else {
            watcher.watch(dir, RecursiveMode::NonRecursive)?;
        }
        *current = Some(watcher);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::mpsc::channel,
        time::{Duration, Instant},
    };

    use super::*;
    use crate::tests::temporary;

    #[test]
    fn tells_what_changed_and_not_what_was_read() {
        let dir = temporary("watch");
        let file = dir.join("a.hastrok.md");
        fs::write(&file, "x").unwrap();
        let watch = Watch::default();
        let (send, events) = channel();
        fs::create_dir(dir.join("below")).unwrap();
        watch
            .set(Some((&dir, &dir)), move |paths| {
                let _ = send.send(paths.to_vec());
            })
            .unwrap();
        fs::read(&file).unwrap();
        assert!(events.recv_timeout(Duration::from_millis(500)).is_err());
        // Not told of what happens further down
        fs::write(dir.join("below").join("b.hastrok.md"), "x").unwrap();
        fs::write(&file, "y").unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let paths = events.recv_timeout(left).unwrap();
            // The folder below may be told of as changed itself (Windows), but not the memo in it
            assert!(!paths.iter().any(|p| p.ends_with("b.hastrok.md")));
            if paths.iter().any(|p| p.ends_with("a.hastrok.md")) {
                break;
            }
        }
        watch.set(None, |_| {}).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lets_others_rename_the_folders_above() {
        let base = temporary("watch-above");
        let root = base.join("vault");
        let dir = root.join("a/b");
        fs::create_dir_all(&dir).unwrap();
        let watch = Watch::default();
        watch.set(Some((&root, &dir)), |_| {}).unwrap();
        fs::rename(root.join("a"), root.join("c")).unwrap();
        fs::rename(&root, base.join("renamed")).unwrap();
        watch.set(None, |_| {}).unwrap();
        fs::remove_dir_all(&base).unwrap();
    }
}
