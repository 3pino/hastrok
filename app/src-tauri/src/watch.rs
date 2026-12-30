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

impl Watch {
    /// Watch `dir`, not what is below it, instead of what was watched; `None` for nothing.
    pub fn set(
        &self,
        dir: Option<&Path>,
        changed: impl Fn(&[PathBuf]) + Send + 'static,
    ) -> notify::Result<()> {
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *current = None;
        let Some(dir) = dir else {
            return Ok(());
        };
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if let Ok(event) = event {
                if changes(&event.kind) {
                    changed(&event.paths);
                }
            }
        })?;
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
        *current = Some(watcher);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc::channel, time::Duration};

    use super::*;
    use crate::tests::temporary;

    #[test]
    fn tells_what_changed_and_not_what_was_read() {
        let dir = temporary("watch");
        let file = dir.join("a.hastrok.md");
        fs::write(&file, "x").unwrap();
        let watch = Watch::default();
        let (send, events) = channel();
        watch
            .set(Some(&dir), move |paths| {
                let _ = send.send(paths.to_vec());
            })
            .unwrap();
        fs::read(&file).unwrap();
        assert!(events.recv_timeout(Duration::from_millis(500)).is_err());
        fs::write(&file, "y").unwrap();
        let paths = events.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(paths.iter().any(|p| p.ends_with("a.hastrok.md")));
        watch.set(None, |_| {}).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
}
