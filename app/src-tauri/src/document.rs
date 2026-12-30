//! A memo file: Markdown that holds the canvas as JSON in a ```hastrok block (docs/format.md). Only the list of
//! objects in that block is rewritten; the rest of the file, and whatever this version does not know in the
//! block, is written back as it was.

use std::collections::HashSet;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// The format this version writes. It goes up only when an older app could not keep a memo safely.
pub const VERSION: u64 = 1;
const OPEN: &str = "```hastrok";
const CLOSE: &str = "```";

/// Why the text of a memo file cannot be used.
#[derive(Debug, PartialEq)]
pub enum Unreadable {
    /// Written by a newer version of the app.
    Newer,
    /// There is no data block.
    NoData,
    /// The data block cannot be read.
    Broken,
}

/// One object of the canvas, as it is written in the file.
#[derive(Clone)]
pub struct Object {
    pub id: String,
    pub raw: Box<RawValue>,
}

impl Object {
    fn new(raw: Box<RawValue>) -> Object {
        #[derive(Deserialize)]
        struct Head {
            id: Option<serde_json::Value>,
        }
        let id = serde_json::from_str::<Head>(raw.get())
            .ok()
            .and_then(|head| head.id?.as_str().map(str::to_owned))
            .unwrap_or_default();
        Object { id, raw }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Added {
    pub object: Box<RawValue>,
    /// The object right above it, when it goes back into the middle of the others.
    #[serde(default)]
    pub before: Option<String>,
}

/// What was done to a memo at one time: ids removed, then objects added.
#[derive(Serialize, Deserialize, Default)]
pub struct Change {
    #[serde(default)]
    pub add: Vec<Added>,
    #[serde(default)]
    pub remove: Vec<String>,
}

pub struct Memo {
    /// The file up to and including the line that opens the block.
    before: String,
    /// The file from the line that closes it.
    after: String,
    /// The fields of the block in their order; `None` is where the objects go.
    fields: Vec<(String, Option<Box<RawValue>>)>,
    objects: Vec<Object>,
    ids: HashSet<String>,
}

/// The lines between the `---` lines at the start of a file.
fn frontmatter(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches('\u{feff}').strip_prefix("---")?;
    let rest = rest.strip_prefix('\r').unwrap_or(rest).strip_prefix('\n')?;
    let mut end = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some(&rest[..end]);
        }
        end += line.len();
    }
    None
}

fn version_line(line: &str) -> Option<&str> {
    line.strip_prefix("hastrok:").map(str::trim)
}

/// `text` with the format version in its front matter.
fn with_version(text: String) -> String {
    let line = format!("hastrok: {VERSION}");
    match frontmatter(&text) {
        Some(lines) if lines.lines().any(|l| version_line(l).is_some()) => text,
        Some(_) => {
            // Right below the opening `---`
            let at = text.find('\n').map_or(text.len(), |i| i + 1);
            let newline = if text[..at].ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            format!("{}{line}{newline}{}", &text[..at], &text[at..])
        }
        None => {
            let rest = text.strip_prefix('\u{feff}');
            let mark = if rest.is_some() { "\u{feff}" } else { "" };
            format!("{mark}---\n{line}\n---\n\n{}", rest.unwrap_or(&text))
        }
    }
}

/// Where the content of the data block starts and ends: the last such block, which is the one this app writes.
fn block(text: &str) -> Result<(usize, usize), Unreadable> {
    let mut at = 0;
    let mut open = None;
    let mut found = None;
    for line in text.split_inclusive('\n') {
        let next = at + line.len();
        let line = line.trim_start_matches('\u{feff}').trim_end();
        match open {
            None if line == OPEN => open = Some(next),
            Some(start) if line == CLOSE => {
                found = Some((start, at));
                open = None;
            }
            _ => {}
        }
        at = next;
    }
    match (found, open) {
        // A block opened after the last whole one was cut off
        (_, Some(_)) => Err(Unreadable::Broken),
        (Some(found), None) => Ok(found),
        (None, None) => Err(Unreadable::NoData),
    }
}

impl Memo {
    pub fn parse(text: &str) -> Result<Memo, Unreadable> {
        let version = frontmatter(text)
            .and_then(|lines| lines.lines().find_map(version_line))
            .and_then(|v| v.parse::<u64>().ok());
        if version.is_some_and(|v| v > VERSION) {
            return Err(Unreadable::Newer);
        }
        let (start, end) = block(text)?;
        let mut data: IndexMap<String, Box<RawValue>> =
            serde_json::from_str(&text[start..end]).map_err(|_| Unreadable::Broken)?;
        let objects: Vec<Box<RawValue>> = match data.get("objects") {
            Some(raw) => serde_json::from_str(raw.get()).map_err(|_| Unreadable::Broken)?,
            None => Vec::new(),
        };
        let objects: Vec<Object> = objects.into_iter().map(Object::new).collect();
        let mut fields: Vec<(String, Option<Box<RawValue>>)> = Vec::new();
        for (key, value) in data.drain(..) {
            let value = (key != "objects").then_some(value);
            fields.push((key, value));
        }
        if fields.iter().all(|(_, value)| value.is_some()) {
            fields.push(("objects".into(), None));
        }
        Ok(Memo {
            before: with_version(text[..start].to_owned()),
            after: text[end..].to_owned(),
            fields,
            ids: objects.iter().map(|o| o.id.clone()).collect(),
            objects,
        })
    }

    /// An empty memo at the end of `text`, keeping all of it. For a new file the text is empty.
    pub fn adopt(text: &str) -> Memo {
        let mut before = text.to_owned();
        if !before.is_empty() {
            if !before.ends_with('\n') {
                before.push('\n');
            }
            before.push('\n');
        }
        before.push_str("%%\n");
        before.push_str(OPEN);
        before.push('\n');
        Memo {
            before: with_version(before),
            after: format!("{CLOSE}\n%%\n"),
            fields: vec![("objects".into(), None)],
            objects: Vec::new(),
            ids: HashSet::new(),
        }
    }

    pub fn objects(&self) -> Vec<Box<RawValue>> {
        self.objects.iter().map(|o| o.raw.clone()).collect()
    }

    pub fn render(&self) -> String {
        let newline = if self.before.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let size: usize = self.objects.iter().map(|o| o.raw.get().len() + 2).sum();
        let mut out = String::with_capacity(self.before.len() + size + self.after.len() + 64);
        out.push_str(&self.before);
        out.push('{');
        for (n, (key, value)) in self.fields.iter().enumerate() {
            if n > 0 {
                out.push(',');
            }
            // A string always serializes
            out.push_str(&serde_json::to_string(key).unwrap_or_default());
            out.push(':');
            match value {
                Some(value) => out.push_str(value.get()),
                None => {
                    // One object in each line
                    out.push('[');
                    for (n, object) in self.objects.iter().enumerate() {
                        if n > 0 {
                            out.push(',');
                        }
                        out.push_str(newline);
                        out.push_str(object.raw.get());
                    }
                    if !self.objects.is_empty() {
                        out.push_str(newline);
                    }
                    out.push(']');
                }
            }
        }
        out.push('}');
        out.push_str(newline);
        out.push_str(&self.after);
        out
    }

    /// Apply a change (app/src/lib/model.ts does the same to the screen's lines). Applying it a second time
    /// changes nothing.
    pub fn apply(&mut self, change: &Change) {
        if !change.remove.is_empty() {
            let gone: HashSet<&str> = change.remove.iter().map(String::as_str).collect();
            self.objects.retain(|o| !gone.contains(o.id.as_str()));
            for id in &change.remove {
                self.ids.remove(id);
            }
        }
        for added in &change.add {
            let object = Object::new(added.object.clone());
            if self.ids.contains(&object.id) {
                if let Some(there) = self.objects.iter_mut().find(|o| o.id == object.id) {
                    *there = object;
                    continue;
                }
            }
            let above = added
                .before
                .as_ref()
                .filter(|id| self.ids.contains(*id))
                .and_then(|id| self.objects.iter().position(|o| &o.id == id));
            self.ids.insert(object.id.clone());
            match above {
                Some(i) => self.objects.insert(i, object),
                None => self.objects.push(object),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(json: &str) -> Change {
        serde_json::from_str(json).unwrap()
    }

    fn ids(memo: &Memo) -> Vec<&str> {
        memo.objects.iter().map(|o| o.id.as_str()).collect()
    }

    const NEW: &str = "---\nhastrok: 1\n---\n\n%%\n```hastrok\n{\"objects\":[]}\n```\n%%\n";

    // The example the screen's tests read too (app/src/lib/format.test.ts)
    #[test]
    fn keeps_the_sample_as_it_is() {
        let text = include_str!("../../testdata/sample.hastrok.md");
        let memo = Memo::parse(text).unwrap();
        assert_eq!(memo.objects.len(), 2);
        assert_eq!(memo.render(), text);
    }

    #[test]
    fn writes_a_new_memo() {
        assert_eq!(Memo::adopt("").render(), NEW);
        assert!(Memo::parse(NEW).is_ok());
    }

    #[test]
    fn writes_one_object_in_each_line() {
        let mut memo = Memo::adopt("");
        memo.apply(&change(
            r#"{"add":[{"object":{"id":"a"}},{"object":{"id":"b"}}]}"#,
        ));
        let text = memo.render();
        assert!(text.contains("{\"objects\":[\n{\"id\":\"a\"},\n{\"id\":\"b\"}\n]}\n```\n"));
        assert_eq!(Memo::parse(&text).unwrap().render(), text);
    }

    #[test]
    fn keeps_what_it_does_not_know() {
        let text = "---\ntags: [a]\nhastrok: 1\n---\n\n# Title\n\n[[Link]] text\n\n```js\nx\n```\n\n%%\n```hastrok\n{\"future\":{\"b\": 1,\"a\":2.50},\"objects\":[\n{\"type\":\"text\",\"id\":\"t\",\"x\":1.0}\n],\"more\":[]}\n```\n%%\nafter\n";
        let mut memo = Memo::parse(text).unwrap();
        assert_eq!(memo.render(), text);
        memo.apply(&change(r#"{"add":[{"object":{"id":"s"}}]}"#));
        assert_eq!(
            memo.render(),
            text.replace("\"x\":1.0}\n", "\"x\":1.0},\n{\"id\":\"s\"}\n")
        );
    }

    #[test]
    fn keeps_windows_line_ends_and_a_byte_order_mark() {
        let text = "\u{feff}---\r\nhastrok: 1\r\n---\r\n\r\n```hastrok\r\n{\"objects\":[\r\n{\"id\":\"a\"}\r\n]}\r\n```\r\n";
        assert_eq!(Memo::parse(text).unwrap().render(), text);
    }

    #[test]
    fn adds_the_version_and_the_block_to_a_text_without_them() {
        let text = Memo::adopt("notes").render();
        assert!(text.starts_with("---\nhastrok: 1\n---\n\nnotes\n\n%%\n```hastrok\n"));
        let text = Memo::adopt("---\ntags: []\n---\nnotes\n").render();
        assert!(text.starts_with("---\nhastrok: 1\ntags: []\n---\nnotes\n\n%%\n"));
    }

    #[test]
    fn tells_why_a_file_cannot_be_used() {
        let why = |text| Memo::parse(text).err().unwrap();
        assert_eq!(why("---\nhastrok: 2\n---\n"), Unreadable::Newer);
        assert_eq!(why("# only text\n"), Unreadable::NoData);
        assert_eq!(why("```hastrok\n{\"objects\":["), Unreadable::Broken);
        assert_eq!(why("```hastrok\n{\"objects\":[\n```\n"), Unreadable::Broken);
        assert_eq!(why("```hastrok\n[]\n```\n"), Unreadable::Broken);
    }

    #[test]
    fn uses_the_last_block() {
        let text =
            "```hastrok\nan example\n```\n\n```hastrok\n{\"objects\":[{\"id\":\"a\"}]}\n```\n";
        assert_eq!(ids(&Memo::parse(text).unwrap()), ["a"]);
    }

    #[test]
    fn removes_and_puts_back_in_place() {
        let mut memo = Memo::adopt("");
        memo.apply(&change(
            r#"{"add":[{"object":{"id":"a"}},{"object":{"id":"b"}},{"object":{"id":"c"}}]}"#,
        ));
        let erase = change(r#"{"remove":["a","b"]}"#);
        memo.apply(&erase);
        assert_eq!(ids(&memo), ["c"]);
        // Put back from the last removed, each below the one that was above it
        let back = change(
            r#"{"add":[{"object":{"id":"b"},"before":"c"},{"object":{"id":"a"},"before":"b"}]}"#,
        );
        memo.apply(&back);
        assert_eq!(ids(&memo), ["a", "b", "c"]);
        // As after a crash, when the change is applied to a file that has it already
        memo.apply(&back);
        assert_eq!(ids(&memo), ["a", "b", "c"]);
    }
}
