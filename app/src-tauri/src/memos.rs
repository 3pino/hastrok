//! The open memos and their saving. A change goes first to a journal in the app's own folder, then the whole
//! memo file is written through a temporary file. What the journal still holds is applied at the next start
//! when the app ended before the file was written. Nothing waits for a time: a write starts when there is a
//! change, and what came in meanwhile is written right after it.
//!
//! The file may be changed by something else (the sync, an editor). Before writing, and when asked, it is read
//! again; a changed one gets the changes that are not in it yet. One that cannot be read is left alone, and the
//! memo goes to a new file.

use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::document::{Change, Memo, Unreadable};

/// The end of a memo's file name.
pub const SUFFIX: &str = ".hastrok.md";

/// What the screen is told about a memo it may have open.
pub enum Event {
    /// The file was changed by something else; these are its objects with this app's changes.
    Reloaded {
        id: String,
        objects: Vec<Box<RawValue>>,
    },
    /// The file could not be read any more, so the memo is now saved at `path`.
    Moved {
        id: String,
        path: PathBuf,
    },
    Failed {
        id: String,
    },
    /// Writing works again after a failure.
    Saved {
        id: String,
    },
}

struct Session {
    /// Where the memo is saved; the id is where it was opened from.
    path: PathBuf,
    /// The saving folder the memo is in. Writing never makes it anew: see `write_once`.
    root: Option<PathBuf>,
    memo: Memo,
    /// The hash of the file as this app last read or wrote it; `None` while there is no file.
    seen: Option<u64>,
    /// Changes in the journal that are not in the file yet, oldest first.
    pending: Vec<Change>,
    writing: bool,
    failed: bool,
    /// The screen has it open.
    held: bool,
}

/// The first line of a journal; a change follows in each of the others.
#[derive(Serialize, Deserialize)]
struct Header {
    id: String,
    path: PathBuf,
    /// Not in the journals of earlier versions.
    #[serde(default)]
    root: Option<PathBuf>,
}

pub struct Store {
    journals: PathBuf,
    sessions: Mutex<HashMap<String, Session>>,
    /// A write ended.
    written: Condvar,
    /// The saving folder chosen now.
    folder: Box<dyn Fn() -> Option<PathBuf> + Send + Sync>,
    notify: Box<dyn Fn(Event) + Send + Sync>,
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// A name for a file that stands for `text` (FNV-1a, the same in every version of the app).
pub fn file_key(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn parse(bytes: &[u8]) -> Result<Memo, Unreadable> {
    let text = std::str::from_utf8(bytes).map_err(|_| Unreadable::Broken)?;
    Memo::parse(text)
}

fn hidden_beside(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.tmp"))
}

/// The file a path stands for: a link stays a link, and what it points to is written.
fn followed(path: &Path) -> PathBuf {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            fs::canonicalize(path).unwrap_or_else(|_| path.into())
        }
        _ => path.into(),
    }
}

/// Write `data` to a new file beside `path`, on the disk before it takes that file's place.
fn prepare(path: &Path, data: &[u8]) -> io::Result<PathBuf> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = hidden_beside(path);
    let written = fs::File::create(&temporary).and_then(|mut file| {
        file.write_all(data)?;
        file.sync_all()
    });
    match written {
        Ok(()) => Ok(temporary),
        Err(error) => {
            // Not left in the folder, where it would be synced
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Put `temporary` in the place of `path`, unless `unchanged` says that something else wrote there meanwhile:
/// then false. Windows does not replace a file that another program has open at that moment, so this tries a
/// few times.
fn replace(
    temporary: &Path,
    path: &Path,
    unchanged: impl Fn() -> io::Result<bool>,
) -> io::Result<bool> {
    let mut tries = 0;
    let result = loop {
        match unchanged() {
            Ok(true) => {}
            other => break other,
        }
        match fs::rename(temporary, path) {
            Err(e) if tries < 10 && e.kind() == io::ErrorKind::PermissionDenied => {
                tries += 1;
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => break Err(e),
            Ok(()) => {
                // The new name too must be on the disk before the journal that stands in for it goes.
                // Not every file system can do this, so a failure here does not fail the save
                #[cfg(unix)]
                if let Some(dir) = path.parent() {
                    let _ = fs::File::open(dir).and_then(|dir| dir.sync_all());
                }
                return Ok(true);
            }
        }
    };
    let _ = fs::remove_file(temporary);
    result
}

/// Write a small file as a whole: what is there stays until the new one is complete.
pub fn write_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let temporary = prepare(path, data)?;
    replace(&temporary, path, || Ok(true)).map(|_| ())
}

/// The name of a memo file without its ending.
fn base_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.strip_suffix(".md")
        .unwrap_or(&name)
        .replacen(".hastrok", "", 1)
}

impl Store {
    pub fn new(
        journals: PathBuf,
        folder: impl Fn() -> Option<PathBuf> + Send + Sync + 'static,
        notify: impl Fn(Event) + Send + Sync + 'static,
    ) -> Arc<Store> {
        Arc::new(Store {
            journals,
            sessions: Mutex::new(HashMap::new()),
            written: Condvar::new(),
            folder: Box::new(folder),
            notify: Box::new(notify),
        })
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Session>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn journal_path(&self, id: &str) -> PathBuf {
        self.journals.join(format!("{}.jsonl", file_key(id)))
    }

    fn read_journal(journal: &Path) -> Option<(Header, Vec<Change>)> {
        let bytes = fs::read(journal).ok()?;
        // By lines of bytes: one cut off by the app being killed need not even be text
        let mut lines = bytes.split(|b| *b == b'\n');
        let header = serde_json::from_slice(lines.next()?).ok()?;
        let changes = lines
            .filter_map(|line| serde_json::from_slice(line).ok())
            .collect();
        Some((header, changes))
    }

    /// Write a memo's journal as a whole, so that its first line is never cut off.
    fn write_journal(
        &self,
        id: &str,
        path: &Path,
        root: Option<&Path>,
        changes: &[Change],
    ) -> io::Result<()> {
        let journal = self.journal_path(id);
        let mut text = serde_json::to_string(&Header {
            id: id.into(),
            path: path.into(),
            root: root.map(Path::to_owned),
        })?;
        for change in changes {
            text.push('\n');
            text.push_str(&serde_json::to_string(change)?);
        }
        let temporary = prepare(&journal, text.as_bytes())?;
        replace(&temporary, &journal, || Ok(true)).map(|_| ())
    }

    /// Put a change at the end of a memo's journal, on the disk before this returns.
    fn log(&self, id: &str, path: &Path, root: Option<&Path>, change: &Change) -> io::Result<()> {
        let journal = self.journal_path(id);
        if !journal.exists() {
            self.write_journal(id, path, root, &[])?;
        }
        // Each starts on a new line, so that one cut off does not spoil the next
        let mut line = String::from("\n");
        line.push_str(&serde_json::to_string(change)?);
        let mut file = fs::OpenOptions::new().append(true).open(journal)?;
        file.write_all(line.as_bytes())?;
        file.sync_data()
    }

    /// Make the journal hold exactly `pending`.
    fn rewrite_journal(
        &self,
        id: &str,
        path: &Path,
        root: Option<&Path>,
        pending: &[Change],
    ) -> io::Result<()> {
        if !pending.is_empty() {
            return self.write_journal(id, path, root, pending);
        }
        match fs::remove_file(self.journal_path(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// A path for a new memo called `name` in `dir` that nothing else has or is about to have.
    fn free_path(&self, sessions: &HashMap<String, Session>, dir: &Path, name: &str) -> PathBuf {
        let mut path = dir.join(format!("{name}{SUFFIX}"));
        let mut n = 1;
        while path.exists()
            || sessions.values().any(|s| s.path == path)
            || self.journal_path(&path.to_string_lossy()).exists()
        {
            n += 1;
            path = dir.join(format!("{name} {n}{SUFFIX}"));
        }
        path
    }

    /// The path for a new memo. The file is made when the first change is written.
    pub fn new_path(&self, dir: &Path, name: &str) -> Result<PathBuf, String> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Err(format!("invalid memo name: {name:?}"));
        }
        Ok(self.free_path(&self.lock(), dir, name))
    }

    fn load(&self, sessions: &HashMap<String, Session>, id: &str) -> Result<Session, String> {
        let journal = Self::read_journal(&self.journal_path(id));
        let (mut path, root, pending) = match journal {
            Some((header, changes)) => (header.path, header.root, changes),
            None => (PathBuf::from(id), None, Vec::new()),
        };
        let root = root.or_else(|| (self.folder)().filter(|folder| path.starts_with(folder)));
        let content = read(&path).map_err(|e| e.to_string())?;
        let mut seen = content.as_deref().map(hash);
        let mut memo = match content.as_deref().map(parse) {
            None => Memo::adopt(""),
            Some(Ok(memo)) => memo,
            Some(Err(Unreadable::NoData)) => Memo::adopt(&String::from_utf8_lossy(
                content.as_deref().unwrap_or_default(),
            )),
            // Changes left in the journal must reach a file: a new one, beside the one that cannot be read
            Some(Err(_)) if !pending.is_empty() => {
                let dir = path.parent().unwrap_or(Path::new(".")).to_owned();
                path = self.free_path(sessions, &dir, &base_name(&path));
                seen = None;
                Memo::adopt("")
            }
            Some(Err(Unreadable::Newer)) => return Err("newer".into()),
            Some(Err(_)) => return Err("unreadable".into()),
        };
        for change in &pending {
            memo.apply(change);
        }
        Ok(Session {
            path,
            root,
            memo,
            seen,
            pending,
            writing: false,
            failed: false,
            held: false,
        })
    }

    /// The open memo, opened now when it was not.
    fn session<'a>(
        &self,
        sessions: &'a mut HashMap<String, Session>,
        id: &str,
    ) -> Result<&'a mut Session, String> {
        if !sessions.contains_key(id) {
            let session = self.load(sessions, id)?;
            sessions.insert(id.into(), session);
        }
        sessions.get_mut(id).ok_or_else(|| "unreadable".into())
    }

    /// The objects of a memo, which stays open until `close`.
    pub fn open(self: &Arc<Self>, id: &str) -> Result<Vec<Box<RawValue>>, String> {
        let mut sessions = self.lock();
        let session = self.session(&mut sessions, id)?;
        session.held = true;
        let objects = session.memo.objects();
        self.start(id, session);
        Ok(objects)
    }

    /// Take a change to a memo. It need not be open: the screen does not open a new one, and writing what an
    /// earlier run left behind closes the memo it wrote.
    pub fn change(self: &Arc<Self>, id: &str, change: &str) -> Result<(), String> {
        let change: Change = serde_json::from_str(change).map_err(|e| e.to_string())?;
        let mut sessions = self.lock();
        let session = self.session(&mut sessions, id)?;
        session.held = true;
        self.log(id, &session.path, session.root.as_deref(), &change)
            .map_err(|e| e.to_string())?;
        session.memo.apply(&change);
        session.pending.push(change);
        self.start(id, session);
        Ok(())
    }

    fn start(self: &Arc<Self>, id: &str, session: &mut Session) {
        if session.writing || session.pending.is_empty() {
            return;
        }
        session.writing = true;
        let store = self.clone();
        let id = id.to_owned();
        thread::spawn(move || store.write_all(&id));
    }

    fn write_all(&self, id: &str) {
        loop {
            match self.write_once(id) {
                Ok(true) => continue,
                Ok(false) => break,
                Err(error) => {
                    eprintln!("failed to write a memo: {error}");
                    if let Some(session) = self.lock().get_mut(id) {
                        session.writing = false;
                        session.failed = true;
                    }
                    (self.notify)(Event::Failed { id: id.into() });
                    break;
                }
            }
        }
        self.written.notify_all();
    }

    /// Write a memo's file once. True when there is more to write.
    fn write_once(&self, id: &str) -> io::Result<bool> {
        let at = |s: &Session| (s.path.clone(), s.root.clone());
        let Some((path, root)) = self.lock().get(id).map(at) else {
            return Ok(false);
        };
        // A saving folder that was renamed or unplugged is not made anew: the memo would be alone in a folder that
        // nothing syncs, and look saved. The lines stay in the journal until the folder is back
        if root.is_some_and(|root| !root.is_dir()) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the saving folder is not there",
            ));
        }
        let current = read(&path)?;
        let mut event = None;
        let (path, text, expected, count) = {
            let mut sessions = self.lock();
            let Some(session) = sessions.get(id) else {
                return Ok(false);
            };
            match current.as_deref() {
                Some(bytes) if session.seen != Some(hash(bytes)) => match parse(bytes) {
                    Ok(mut theirs) => {
                        if let Some(session) = sessions.get_mut(id) {
                            for change in &session.pending {
                                theirs.apply(change);
                            }
                            event = Some(Event::Reloaded {
                                id: id.into(),
                                objects: theirs.objects(),
                            });
                            session.memo = theirs;
                            session.seen = Some(hash(bytes));
                        }
                    }
                    Err(_) => {
                        let dir = path.parent().unwrap_or(Path::new(".")).to_owned();
                        let to = self.free_path(&sessions, &dir, &base_name(&path));
                        if let Some(session) = sessions.get_mut(id) {
                            let root = session.root.as_deref();
                            self.rewrite_journal(id, &to, root, &session.pending)?;
                            session.path = to.clone();
                            session.seen = None;
                        }
                        event = Some(Event::Moved {
                            id: id.into(),
                            path: to,
                        });
                    }
                },
                // Removed by something else while there are changes: it comes back with them
                None => {
                    if let Some(session) = sessions.get_mut(id) {
                        session.seen = None;
                    }
                }
                Some(_) => {}
            }
            let Some(session) = sessions.get(id) else {
                return Ok(false);
            };
            (
                session.path.clone(),
                session.memo.render(),
                session.seen,
                session.pending.len(),
            )
        };
        if let Some(event) = event {
            (self.notify)(event);
        }
        let file = followed(&path);
        let temporary = prepare(&file, text.as_bytes())?;
        // Something else may have written the file while this was made ready: then start over
        let unchanged =
            || -> io::Result<bool> { Ok(read(&file)?.as_deref().map(hash) == expected) };
        if !replace(&temporary, &file, unchanged)? {
            return Ok(true);
        }
        let (more, recovered) = {
            let mut sessions = self.lock();
            let Some(session) = sessions.get_mut(id) else {
                return Ok(false);
            };
            session.seen = Some(hash(text.as_bytes()));
            session.pending.drain(..count);
            let root = session.root.as_deref();
            self.rewrite_journal(id, &session.path, root, &session.pending)?;
            session.writing = !session.pending.is_empty();
            (session.writing, std::mem::take(&mut session.failed))
        };
        if recovered {
            (self.notify)(Event::Saved { id: id.into() });
        }
        Ok(more)
    }

    /// Wait until every change is in the file. Returns where the memo is saved.
    pub fn flush(self: &Arc<Self>, id: &str) -> Result<PathBuf, String> {
        let mut sessions = self.lock();
        if let Some(session) = sessions.get_mut(id) {
            self.start(id, session);
        }
        let sessions = self
            .written
            .wait_while(sessions, |all| all.get(id).is_some_and(|s| s.writing))
            .unwrap_or_else(PoisonError::into_inner);
        match sessions.get(id) {
            Some(session) if !session.pending.is_empty() => Err("failed to save".into()),
            Some(session) => Ok(session.path.clone()),
            None => Ok(id.into()),
        }
    }

    /// Forget a memo the screen does not have open, when all of it is in the file.
    fn forget(&self, id: &str) {
        let mut sessions = self.lock();
        if sessions
            .get(id)
            .is_some_and(|s| !s.held && !s.writing && s.pending.is_empty())
        {
            sessions.remove(id);
        }
    }

    /// Save and leave a memo. One that could not be saved is kept, and tried again by `recover`.
    pub fn close(self: &Arc<Self>, id: &str) -> Result<PathBuf, String> {
        if let Some(session) = self.lock().get_mut(id) {
            session.held = false;
        }
        let path = self.flush(id)?;
        self.forget(id);
        Ok(path)
    }

    /// The objects of an open memo when its file was changed by something else.
    pub fn check(&self, id: &str) -> Option<Vec<Box<RawValue>>> {
        let path = self.lock().get(id)?.path.clone();
        let bytes = read(&path).ok()??;
        let mut sessions = self.lock();
        let session = sessions.get_mut(id)?;
        let now = hash(&bytes);
        // A write in progress looks at the file itself; one that cannot be read is dealt with when writing
        if session.writing || session.path != path || session.seen == Some(now) {
            return None;
        }
        let mut theirs = parse(&bytes).ok()?;
        for change in &session.pending {
            theirs.apply(change);
        }
        session.memo = theirs;
        session.seen = Some(now);
        Some(session.memo.objects())
    }

    /// Where an open memo is saved.
    pub fn path(&self, id: &str) -> PathBuf {
        self.lock()
            .get(id)
            .map_or_else(|| PathBuf::from(id), |s| s.path.clone())
    }

    /// The objects of an open memo with what its file holds now, for the reload button.
    pub fn reload(self: &Arc<Self>, id: &str) -> Result<Vec<Box<RawValue>>, String> {
        // What is not written yet goes in first; on failure it stays on top of what is read below
        let _ = self.flush(id);
        let (path, root, written) = {
            let mut sessions = self.lock();
            let session = self.session(&mut sessions, id)?;
            let root = session.root.clone();
            (session.path.clone(), root, session.seen.is_some())
        };
        if root.is_some_and(|root| !root.is_dir()) {
            return Err("folder".into());
        }
        match read(&path).map_err(|e| e.to_string())? {
            Some(bytes) => match parse(&bytes) {
                Ok(_) => {}
                Err(Unreadable::Newer) => return Err("newer".into()),
                Err(_) => return Err("unreadable".into()),
            },
            // A memo that was never written has no file to miss
            None if written => return Err("missing".into()),
            None => {}
        }
        self.check(id);
        self.lock()
            .get(id)
            .map(|s| s.memo.objects())
            .ok_or_else(|| "unreadable".into())
    }

    /// Whether everything at or below `path` is in its file. What is open there is then forgotten, so that it
    /// can be moved or removed.
    pub fn release(self: &Arc<Self>, path: &Path) -> bool {
        self.recover();
        let mut sessions = self.lock();
        if sessions
            .values()
            .any(|s| s.path.starts_with(path) && (s.writing || !s.pending.is_empty()))
        {
            return false;
        }
        // A memo whose file cannot be read keeps its journal without being open
        let left = fs::read_dir(&self.journals)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|e| Self::read_journal(&e.path()))
            .any(|(header, changes)| !changes.is_empty() && header.path.starts_with(path));
        if !left {
            sessions.retain(|_, s| !s.path.starts_with(path));
        }
        !left
    }

    /// Write what is in no file yet: what journals hold from before the app ended, and what could not be
    /// written when its memo was left.
    pub fn recover(self: &Arc<Self>) {
        let Ok(entries) = fs::read_dir(&self.journals) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let Some((header, changes)) = Self::read_journal(&entry.path()) else {
                continue;
            };
            {
                let mut sessions = self.lock();
                if sessions.get(&header.id).is_some_and(|s| s.held) {
                    continue;
                }
                if changes.is_empty() {
                    if !sessions.contains_key(&header.id) {
                        let _ = fs::remove_file(entry.path());
                    }
                    continue;
                }
                if self.session(&mut sessions, &header.id).is_err() {
                    continue;
                }
            }
            // A failure leaves the journal for the next time
            if self.flush(&header.id).is_ok() {
                self.forget(&header.id);
            }
        }
    }
}

/// The objects of a memo, without opening it.
pub fn read_objects(path: &Path) -> Result<Vec<Box<RawValue>>, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let memo = parse(&bytes).map_err(|_| "unreadable")?;
    Ok(memo.objects())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{channel, Receiver};

    use super::*;

    struct Fixture {
        root: PathBuf,
        store: Arc<Store>,
        events: Receiver<Event>,
    }

    fn fixture(name: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!("hastrok-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let (send, events) = channel();
        let folder = root.join("vault");
        fs::create_dir_all(&folder).unwrap();
        let store = Store::new(
            root.join("journal"),
            move || Some(folder.clone()),
            move |event| {
                let _ = send.send(event);
            },
        );
        Fixture {
            root,
            store,
            events,
        }
    }

    impl Fixture {
        fn id(&self) -> String {
            self.root
                .join("vault/hastrok/a.hastrok.md")
                .to_string_lossy()
                .into_owned()
        }

        fn add(&self, stroke: &str) {
            let change = format!(r#"{{"add":[{{"object":{{"id":"{stroke}"}}}}]}}"#);
            self.store.change(&self.id(), &change).unwrap();
        }

        fn ids(path: &Path) -> Vec<String> {
            #[derive(Deserialize)]
            struct Id {
                id: String,
            }
            read_objects(path)
                .unwrap()
                .iter()
                .map(|raw| serde_json::from_str::<Id>(raw.get()).unwrap().id)
                .collect()
        }

        fn journals(&self) -> usize {
            fs::read_dir(self.root.join("journal")).map_or(0, |d| d.count())
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn writes_the_changes_and_clears_the_journal() {
        let f = fixture("write");
        let id = f.id();
        assert!(f.store.open(&id).unwrap().is_empty());
        // A memo that was never written on leaves no file
        f.store.close(&id).unwrap();
        assert!(!Path::new(&id).exists());
        f.store.open(&id).unwrap();
        f.add("1");
        f.add("2");
        assert_eq!(f.store.close(&id).unwrap(), Path::new(&id));
        assert_eq!(Fixture::ids(Path::new(&id)), ["1", "2"]);
        assert_eq!(f.journals(), 0);
        assert_eq!(f.store.open(&id).unwrap().len(), 2);
        // Only the files of the memo remain
        assert_eq!(
            fs::read_dir(Path::new(&id).parent().unwrap())
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn saves_a_new_memo_as_the_screen_makes_it() {
        let f = fixture("new");
        // The screen asks for a path and sends the lines, without opening it
        let path = f
            .store
            .new_path(&f.root.join("vault/hastrok"), "n")
            .unwrap();
        let id = path.to_string_lossy().into_owned();
        f.store
            .change(&id, r#"{"add":[{"object":{"id":"1"}}]}"#)
            .unwrap();
        assert_eq!(f.store.close(&id).unwrap(), path);
        assert_eq!(Fixture::ids(&path), ["1"]);
        assert_eq!(f.journals(), 0);
    }

    #[test]
    fn keeps_both_when_the_file_changed_outside() {
        let f = fixture("merge");
        let id = f.id();
        f.store.open(&id).unwrap();
        f.add("1");
        f.store.flush(&id).unwrap();
        // As the sync would, with a stroke written on another device and text written in Obsidian
        let text = fs::read_to_string(&id).unwrap();
        let text = text
            .replace("{\"id\":\"1\"}", "{\"id\":\"1\"},\n{\"id\":\"other\"}")
            .replace("%%\n```hastrok", "note\n\n%%\n```hastrok");
        fs::write(&id, &text).unwrap();
        f.add("2");
        f.store.flush(&id).unwrap();
        assert_eq!(Fixture::ids(Path::new(&id)), ["1", "other", "2"]);
        assert!(fs::read_to_string(&id).unwrap().contains("note\n\n%%"));
        assert!(matches!(
            f.events.try_recv(),
            Ok(Event::Reloaded { objects, .. }) if objects.len() == 3
        ));
    }

    #[test]
    fn shows_an_outside_change_when_asked() {
        let f = fixture("check");
        let id = f.id();
        f.store.open(&id).unwrap();
        f.add("1");
        f.store.flush(&id).unwrap();
        assert!(f.store.check(&id).is_none());
        let text = fs::read_to_string(&id).unwrap();
        fs::write(&id, text.replace("{\"id\":\"1\"}", "{\"id\":\"3\"}")).unwrap();
        assert_eq!(f.store.check(&id).unwrap().len(), 1);
        assert!(f.store.check(&id).is_none());
    }

    #[test]
    fn leaves_an_unreadable_file_and_saves_beside_it() {
        let f = fixture("unreadable");
        let id = f.id();
        f.store.open(&id).unwrap();
        f.add("1");
        f.store.flush(&id).unwrap();
        fs::write(&id, "all gone").unwrap();
        f.add("2");
        let path = f.store.close(&id).unwrap();
        assert!(path.ends_with("a 2.hastrok.md"));
        assert_eq!(Fixture::ids(&path), ["1", "2"]);
        assert_eq!(fs::read_to_string(&id).unwrap(), "all gone");
        assert!(matches!(f.events.try_recv(), Ok(Event::Moved { .. })));
        assert_eq!(f.journals(), 0);
    }

    #[test]
    fn writes_what_was_left_in_the_journal() {
        let f = fixture("recover");
        let id = f.id();
        // The app was killed after the journal and before the file
        let change = serde_json::from_str(r#"{"add":[{"object":{"id":"1"}}]}"#).unwrap();
        f.store.log(&id, Path::new(&id), None, &change).unwrap();
        // And in the middle of a later change, in the middle of a character
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(f.store.journal_path(&id))
            .unwrap();
        journal
            .write_all(b"\n{\"add\":[{\"object\":{\"note\":\"\xe3\x81")
            .unwrap();
        f.store.recover();
        assert_eq!(Fixture::ids(Path::new(&id)), ["1"]);
        assert_eq!(f.journals(), 0);
    }

    #[test]
    fn does_not_open_a_newer_memo() {
        let f = fixture("newer");
        let id = f.id();
        fs::create_dir_all(Path::new(&id).parent().unwrap()).unwrap();
        fs::write(&id, "---\nhastrok: 2\n---\n").unwrap();
        assert_eq!(f.store.open(&id).err().unwrap(), "newer");
    }

    #[test]
    fn keeps_the_journal_while_the_file_cannot_be_written() {
        let f = fixture("failed");
        let id = f.id();
        // A directory in the way of the temporary file
        let temporary = hidden_beside(Path::new(&id));
        fs::create_dir_all(&temporary).unwrap();
        f.store.open(&id).unwrap();
        f.add("1");
        assert!(f.store.flush(&id).is_err());
        assert_eq!(f.journals(), 1);
        fs::remove_dir(&temporary).unwrap();
        f.store.close(&id).unwrap();
        assert_eq!(Fixture::ids(Path::new(&id)), ["1"]);
        assert_eq!(f.journals(), 0);
    }

    #[test]
    fn writes_later_what_could_not_be_written_when_left() {
        let f = fixture("later");
        let id = f.id();
        let temporary = hidden_beside(Path::new(&id));
        fs::create_dir_all(&temporary).unwrap();
        f.add("1");
        assert!(f.store.close(&id).is_err());
        fs::remove_dir(&temporary).unwrap();
        // As when the list is shown again
        f.store.recover();
        assert_eq!(Fixture::ids(Path::new(&id)), ["1"]);
        assert_eq!(f.journals(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn writes_through_a_link() {
        let f = fixture("link");
        let id = f.id();
        let target = f.root.join("elsewhere.hastrok.md");
        fs::write(&target, Memo::adopt("").render()).unwrap();
        fs::create_dir_all(Path::new(&id).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &id).unwrap();
        f.add("1");
        f.store.close(&id).unwrap();
        assert!(fs::symlink_metadata(&id).unwrap().is_symlink());
        assert_eq!(Fixture::ids(&target), ["1"]);
    }

    #[test]
    fn reloads_what_the_file_holds_now() {
        let f = fixture("reload");
        let id = f.id();
        // Not written yet: there is nothing to miss
        assert!(f.store.reload(&id).unwrap().is_empty());
        f.add("1");
        f.store.flush(&id).unwrap();
        let text = fs::read_to_string(&id).unwrap();
        fs::write(&id, text.replace("{\"id\":\"1\"}", "{\"id\":\"3\"}")).unwrap();
        assert_eq!(f.store.reload(&id).unwrap().len(), 1);
        assert_eq!(f.store.reload(&id).unwrap()[0].get(), "{\"id\":\"3\"}");
        fs::write(&id, "all gone").unwrap();
        assert_eq!(f.store.reload(&id).err().unwrap(), "unreadable");
        fs::remove_file(&id).unwrap();
        assert_eq!(f.store.reload(&id).err().unwrap(), "missing");
    }

    #[test]
    fn keeps_a_memo_in_place_while_it_has_unwritten_lines() {
        let f = fixture("release");
        let id = f.id();
        let dir = f.root.join("vault");
        let temporary = hidden_beside(Path::new(&id));
        fs::create_dir_all(&temporary).unwrap();
        f.add("1");
        assert!(!f.store.release(&dir));
        // Elsewhere is not held back
        assert!(f.store.release(&dir.join("other")));
        // Until the write has failed, or it may succeed once the way is clear
        assert!(f.store.flush(&id).is_err());
        fs::remove_dir(&temporary).unwrap();
        assert!(f.store.close(&id).is_ok());
        assert!(f.store.release(&dir));
    }

    #[test]
    fn does_not_make_a_saving_folder_that_is_gone() {
        let f = fixture("gone");
        let id = f.id();
        let vault = f.root.join("vault");
        let away = f.root.join("renamed");
        f.store.open(&id).unwrap();
        f.add("1");
        f.store.flush(&id).unwrap();
        fs::rename(&vault, &away).unwrap();
        f.add("2");
        assert!(f.store.close(&id).is_err());
        assert_eq!(f.store.reload(&id).err().unwrap(), "folder");
        f.store.recover();
        assert!(!vault.exists());
        assert_eq!(f.journals(), 1);
        // And after the app was ended meanwhile
        let folder = away.clone();
        let store = Store::new(f.root.join("journal"), move || Some(folder.clone()), |_| {});
        store.recover();
        assert!(!vault.exists());
        fs::rename(&away, &vault).unwrap();
        store.recover();
        assert_eq!(Fixture::ids(Path::new(&id)), ["1", "2"]);
        assert_eq!(f.journals(), 0);
    }

    #[test]
    fn gives_new_memos_names_of_their_own() {
        let f = fixture("names");
        let dir = f.root.join("vault");
        let first = f.store.new_path(&dir, "n").unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(&first, "").unwrap();
        assert!(f
            .store
            .new_path(&dir, "n")
            .unwrap()
            .ends_with("n 2.hastrok.md"));
        assert!(f.store.new_path(&dir, "../x").is_err());
    }
}
