//! A TOML file changed a key at a time, the rest left as it was written: comments, blank
//! lines, the order of keys and how each value is spelled. `config.toml` and
//! `.local/local.toml` are edited by hand as well as by the tools, so nothing a tool saves
//! may cost what someone typed there.
//!
//! A setting is named by its path of keys: `["core", "build"]` is `build` in `[core]`.
//! Values go in and out as `toml::Value`, which is what the rest of dj reads them as.
//!
//! A comment here is the block of `#` lines directly above a key or a table's header, with
//! no blank line between: the note someone left on that setting.

use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

pub struct TomlFile {
    path: PathBuf,
    doc: DocumentMut,
}

impl TomlFile {
    /// The file at `path`; one that isn't there yet is empty, and `save` makes it.
    pub fn open(path: &Path) -> Result<TomlFile> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        TomlFile::parse(path, &text)
    }

    /// `text` as the file at `path` (which `save` writes).
    pub fn parse(path: &Path, text: &str) -> Result<TomlFile> {
        let doc = text.parse::<DocumentMut>().with_context(|| format!("parsing {}", path.display()))?;
        Ok(TomlFile { path: path.to_path_buf(), doc })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file's text as `save` would write it.
    pub fn text(&self) -> String {
        self.doc.to_string()
    }

    /// Writes the file (through a temporary file beside it), making its folder if needed.
    pub fn save(&self) -> Result<()> {
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        }
        crate::project::write_atomic(&self.path, &self.text()).with_context(|| format!("writing {}", self.path.display()))
    }

    /// The value at `path`, if the file has one.
    pub fn get(&self, path: &[&str]) -> Option<toml::Value> {
        let mut item = self.doc.as_item();
        for k in path {
            item = item.as_table_like()?.get(k)?;
        }
        from_item(item)
    }

    /// Sets the value at `path`, making the tables above it that aren't there. A table is
    /// set key by key: its keys that `value` doesn't have are removed, and those it keeps
    /// stay where they are with their comments. Anything else replaces what was there, and
    /// the key keeps its place and its comment.
    pub fn set(&mut self, path: &[&str], value: &toml::Value) -> Result<()> {
        let Some((last, above)) = path.split_last() else { bail!("no key to set") };
        let mut table = self.doc.as_item_mut();
        for k in above {
            let t = table.as_table_like_mut().ok_or_else(|| anyhow!("`{}` isn't a table in {}", path.join("."), self.path.display()))?;
            if t.get(k).is_none() {
                t.insert(k, Item::Table(Table::new()));
            }
            table = t.get_mut(k).expect("just made");
        }
        let inline = table.is_inline_table() || matches!(table, Item::Value(_));
        let t = table.as_table_like_mut().ok_or_else(|| anyhow!("`{}` isn't a table in {}", path.join("."), self.path.display()))?;
        set_in(t, last, value, inline);
        Ok(())
    }

    /// Removes the value at `path`, and each table above it that this leaves empty and
    /// without a comment. Returns whether there was one.
    pub fn remove(&mut self, path: &[&str]) -> bool {
        fn go(item: &mut Item, path: &[&str]) -> bool {
            let Some((first, rest)) = path.split_first() else { return false };
            let Some(t) = item.as_table_like_mut() else { return false };
            if rest.is_empty() {
                return t.remove(first).is_some();
            }
            let Some(child) = t.get_mut(first) else { return false };
            let removed = go(child, rest);
            let empty = child.as_table_like().is_some_and(|c| c.is_empty()) && comment_of(child.as_table().map(|c| c.decor())).is_none();
            if removed && empty {
                t.remove(first);
            }
            removed
        }
        go(self.doc.as_item_mut(), path)
    }

    /// The comment on the key or table at `path`: the `#` lines directly above it, without
    /// their `#`. None when there is none, or nothing is at `path`.
    pub fn comment(&self, path: &[&str]) -> Option<String> {
        let (last, above) = path.split_last()?;
        let mut item = self.doc.as_item();
        for k in above {
            item = item.as_table_like()?.get(k)?;
        }
        let parent = item.as_table()?;
        match parent.get(last)? {
            // A table's comment is above its `[header]`.
            Item::Table(t) => comment_of(Some(t.decor())),
            Item::ArrayOfTables(a) => comment_of(a.get(0).map(|t| t.decor())),
            _ => comment_of(parent.key(last).map(|k| k.leaf_decor())),
        }
    }

    /// Sets the comment on the key or table at `path` (an empty one removes it). What is
    /// above the comment, blank lines and comments set apart from it, stays.
    pub fn set_comment(&mut self, path: &[&str], text: &str) -> Result<()> {
        let nothing = || anyhow!("`{}` isn't set in {}, so it can't carry a comment", path.join("."), self.path.display());
        let (last, above) = path.split_last().ok_or_else(nothing)?;
        let mut item = self.doc.as_item_mut();
        for k in above {
            item = item.as_table_like_mut().and_then(|t| t.get_mut(k)).ok_or_else(nothing)?;
        }
        let parent = item.as_table_mut().ok_or_else(|| anyhow!("`{}` is in an inline table in {}, which can't carry a comment", path.join("."), self.path.display()))?;
        let is_value = !matches!(parent.get(last).ok_or_else(nothing)?, Item::Table(_) | Item::ArrayOfTables(_));
        let mut key;
        let decor = if is_value {
            key = parent.key_mut(last).ok_or_else(nothing)?;
            key.leaf_decor_mut()
        } else {
            match parent.get_mut(last).ok_or_else(nothing)? {
                Item::Table(t) => t.decor_mut(),
                Item::ArrayOfTables(a) => a.get_mut(0).ok_or_else(nothing)?.decor_mut(),
                _ => unreachable!("checked above"),
            }
        };
        let old = decor.prefix().and_then(|p| p.as_str()).unwrap_or("").to_string();
        let (keep, _) = split_comment(&old);
        let mut new = keep.to_string();
        for line in text.trim().lines() {
            let line = line.trim_end();
            new.push_str(if line.is_empty() { "#" } else { "# " });
            new.push_str(line);
            new.push('\n');
        }
        decor.set_prefix(new);
        Ok(())
    }
}

/// What is before a key or header, split into what comes before its comment and the
/// comment's lines: the unbroken run of `#` lines at the end.
fn split_comment(prefix: &str) -> (&str, Vec<&str>) {
    let mut start = prefix.len();
    let mut lines = vec![];
    for line in prefix.split_inclusive('\n').rev() {
        if !line.trim_start().starts_with('#') {
            break;
        }
        start -= line.len();
        lines.push(line);
    }
    lines.reverse();
    (&prefix[..start], lines)
}

fn comment_of(decor: Option<&toml_edit::Decor>) -> Option<String> {
    let prefix = decor?.prefix()?.as_str()?;
    let (_, lines) = split_comment(prefix);
    if lines.is_empty() {
        return None;
    }
    let text: Vec<&str> = lines.iter().map(|l| l.trim().trim_start_matches('#')).map(|l| l.strip_prefix(' ').unwrap_or(l).trim_end()).collect();
    Some(text.join("\n"))
}

/// Sets `key` in `table` to `value`. `inline`: the table is an inline one, so tables below
/// it are inline too.
fn set_in(table: &mut dyn toml_edit::TableLike, key: &str, value: &toml::Value, inline: bool) {
    match (table.get_mut(key), value) {
        // A table that is there is changed key by key.
        (Some(old), toml::Value::Table(new)) if old.is_table_like() => {
            let inline = inline || old.is_inline_table();
            let t = old.as_table_like_mut().expect("checked");
            let gone: Vec<String> = t.iter().map(|(k, _)| k.to_string()).filter(|k| !new.contains_key(k)).collect();
            let mut resized = !gone.is_empty();
            for k in gone {
                t.remove(&k);
            }
            let before = t.len();
            for (k, v) in new {
                set_in(t, k, v, inline);
            }
            resized |= t.len() != before;
            // An inline table that gained or lost a key is spaced evenly again.
            if let (true, Some(it)) = (resized, old.as_inline_table_mut()) {
                it.fmt();
            }
        }
        // A list of tables that is there (`[[key]]` blocks) is changed entry by entry: the
        // first stays the first and keeps its comments, and so on; entries past the new
        // list's end go, and new ones are added after the last.
        (Some(Item::ArrayOfTables(old)), toml::Value::Array(new)) if !new.is_empty() && new.iter().all(|x| x.is_table()) => {
            while old.len() > new.len() {
                old.remove(old.len() - 1);
            }
            for (i, entry) in new.iter().enumerate() {
                let toml::Value::Table(entry) = entry else { continue };
                match old.get_mut(i) {
                    Some(t) => {
                        let gone: Vec<String> = t.iter().map(|(k, _)| k.to_string()).filter(|k| !entry.contains_key(k)).collect();
                        for k in gone {
                            t.remove(&k);
                        }
                        for (k, v) in entry {
                            set_in(t, k, v, false);
                        }
                    }
                    None => {
                        if let Item::Table(t) = to_item(&toml::Value::Table(entry.clone()), false) {
                            old.push(t);
                        }
                    }
                }
            }
        }
        // The same value stays as it is spelled (`0x10`, a string's quotes).
        (Some(old), _) if from_item(old).as_ref() == Some(value) => {}
        (Some(old), _) => {
            let mut item = to_item(value, inline);
            // What is written beside the old value (`x = 1  # why`) stays with the new one.
            if let (Item::Value(old), Item::Value(new)) = (&*old, &mut item) {
                *new.decor_mut() = old.decor().clone();
            }
            *old = item;
        }
        (None, _) => {
            table.insert(key, to_item(value, inline));
        }
    }
}

fn to_value(v: &toml::Value) -> Value {
    match v {
        toml::Value::String(s) => Value::from(s.as_str()),
        toml::Value::Integer(i) => Value::from(*i),
        toml::Value::Float(f) => Value::from(*f),
        toml::Value::Boolean(b) => Value::from(*b),
        toml::Value::Datetime(d) => d.to_string().parse::<toml_edit::Datetime>().map(Value::from).unwrap_or_else(|_| Value::from(d.to_string())),
        toml::Value::Array(a) => Value::Array(a.iter().map(to_value).collect::<Array>()),
        toml::Value::Table(t) => {
            let mut it = InlineTable::new();
            for (k, v) in t {
                it.insert(k, to_value(v));
            }
            Value::InlineTable(it)
        }
    }
}

fn to_item(v: &toml::Value, inline: bool) -> Item {
    match v {
        toml::Value::Table(t) if !inline => {
            let mut table = Table::new();
            for (k, v) in t {
                table.insert(k, to_item(v, false));
            }
            Item::Table(table)
        }
        // A list of tables is `[[key]]` blocks, as the files are written by hand.
        toml::Value::Array(a) if !inline && !a.is_empty() && a.iter().all(|x| x.is_table()) => {
            let mut tables = ArrayOfTables::new();
            for x in a {
                if let Item::Table(t) = to_item(x, false) {
                    tables.push(t);
                }
            }
            Item::ArrayOfTables(tables)
        }
        _ => Item::Value(to_value(v)),
    }
}

fn from_item(item: &Item) -> Option<toml::Value> {
    Some(match item {
        Item::None => return None,
        Item::Value(v) => from_value(v),
        Item::Table(t) => toml::Value::Table(t.iter().filter_map(|(k, v)| Some((k.to_string(), from_item(v)?))).collect()),
        Item::ArrayOfTables(a) => toml::Value::Array(a.iter().map(|t| toml::Value::Table(t.iter().filter_map(|(k, v)| Some((k.to_string(), from_item(v)?))).collect())).collect()),
    })
}

fn from_value(v: &Value) -> toml::Value {
    match v {
        Value::String(s) => toml::Value::String(s.value().clone()),
        Value::Integer(i) => toml::Value::Integer(*i.value()),
        Value::Float(f) => toml::Value::Float(*f.value()),
        Value::Boolean(b) => toml::Value::Boolean(*b.value()),
        Value::Datetime(d) => d.value().to_string().parse::<toml::value::Datetime>().map(toml::Value::Datetime).unwrap_or_else(|_| toml::Value::String(d.value().to_string())),
        Value::Array(a) => toml::Value::Array(a.iter().map(from_value).collect()),
        Value::InlineTable(t) => toml::Value::Table(t.iter().map(|(k, v)| (k.to_string(), from_value(v))).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# The project.\nformat = 1\nname = \"Game\"   # as on the box\n\n# Pinned: don't touch.\n[core]\nname = \"mesen\"\n\n# Set apart.\n\n# Repinned after the lag fix.\n# Twice.\nbuild = \"a\"\n\n[core.options]\nb = \"1\"\na = \"2\"\n\n[[ports]]\nport = 1\n";

    fn file(text: &str) -> TomlFile {
        TomlFile::parse(Path::new("config.toml"), text).unwrap()
    }

    #[test]
    fn a_change_leaves_the_rest_as_written() {
        let mut f = file(TEXT);
        assert_eq!(f.text(), TEXT);
        f.set(&["core", "build"], &"b".into()).unwrap();
        f.set(&["name"], &"Other".into()).unwrap();
        assert_eq!(f.text(), TEXT.replace("build = \"a\"", "build = \"b\"").replace("\"Game\"   # as on the box", "\"Other\"   # as on the box"));
        assert_eq!(f.get(&["core", "build"]), Some("b".into()));
        assert_eq!(f.get(&["core", "nothing"]), None);
        assert_eq!(f.get(&["ports"]).unwrap()[0]["port"].as_integer(), Some(1));
    }

    #[test]
    fn new_keys_and_tables() {
        let mut f = file("");
        f.set(&["rom", "path"], &"a.nes".into()).unwrap();
        f.set(&["database"], &false.into()).unwrap();
        assert_eq!(f.text(), "database = false\n\n[rom]\npath = \"a.nes\"\n");
        // Removing the last key of a table removes the table.
        assert!(f.remove(&["rom", "path"]));
        assert!(!f.remove(&["rom", "path"]));
        assert_eq!(f.text(), "database = false\n");

        // A table with a comment stays when it empties.
        let mut f = file("# Mine.\n[rom]\npath = \"a\"\n");
        assert!(f.remove(&["rom", "path"]));
        assert_eq!(f.text(), "# Mine.\n[rom]\n");
    }

    #[test]
    fn a_table_is_set_key_by_key() {
        let mut f = file(TEXT);
        let new: toml::Table = toml::from_str("a = \"2\"\nc = \"3\"\n").unwrap();
        f.set(&["core", "options"], &toml::Value::Table(new)).unwrap();
        // `b` went, `a` stayed where it was, `c` is new.
        assert!(f.text().contains("[core.options]\na = \"2\"\nc = \"3\"\n"), "{}", f.text());
        // A list of tables is written as [[blocks]].
        let ports: toml::Table = toml::from_str("[[ports]]\nport = 1\n[[ports]]\nport = 2\n").unwrap();
        f.set(&["ports"], &ports["ports"]).unwrap();
        assert!(f.text().ends_with("[[ports]]\nport = 1\n\n[[ports]]\nport = 2\n"), "{}", f.text());
    }

    #[test]
    fn a_list_of_tables_is_set_entry_by_entry() {
        let text = "[[ports]]\n# Player one.\nport = 1\ndevice = \"JOYPAD\"   # the pad\nhide = [\"X\"]\n\n# The second.\n[[ports]]\nport = 2\ndevice = \"JOYPAD\"\n\n[hash]\nregions = [\"RAM\"]\n";
        let list = |t: &str| toml::from_str::<toml::Table>(t).unwrap()["ports"].clone();
        let mut f = file(text);
        // One key changed, one removed, and an entry added: the rest is as written.
        f.set(&["ports"], &list("[[ports]]\nport = 1\ndevice = \"MOUSE\"\n[[ports]]\nport = 2\ndevice = \"JOYPAD\"\n[[ports]]\nport = 3\ndevice = \"NONE\"\n")).unwrap();
        let out = f.text();
        assert!(out.starts_with("[[ports]]\n# Player one.\nport = 1\ndevice = \"MOUSE\"   # the pad\n\n# The second.\n[[ports]]\nport = 2\ndevice = \"JOYPAD\"\n"), "{out}");
        assert_eq!(f.get(&["ports"]).unwrap().as_array().unwrap().len(), 3);
        assert_eq!(f.get(&["hash", "regions"]).unwrap().as_array().unwrap().len(), 1);
        // A shorter list drops the entries past its end.
        f.set(&["ports"], &list("[[ports]]\nport = 1\ndevice = \"MOUSE\"\n")).unwrap();
        assert_eq!(f.get(&["ports"]).unwrap().as_array().unwrap().len(), 1);
        assert!(f.text().contains("# Player one.") && !f.text().contains("# The second."), "{}", f.text());
    }

    #[test]
    fn comments() {
        let mut f = file(TEXT);
        assert_eq!(f.comment(&["format"]).as_deref(), Some("The project."));
        assert_eq!(f.comment(&["name"]), None);
        assert_eq!(f.comment(&["core"]).as_deref(), Some("Pinned: don't touch."));
        assert_eq!(f.comment(&["core", "build"]).as_deref(), Some("Repinned after the lag fix.\nTwice."));
        assert_eq!(f.comment(&["core", "nothing"]), None);

        // A new comment, a changed one (what is set apart above it stays), and one removed.
        f.set_comment(&["name"], "The title.\n\nAs on the box.").unwrap();
        f.set_comment(&["core", "build"], "Repinned.").unwrap();
        f.set_comment(&["core"], "").unwrap();
        f.set_comment(&["core", "options"], "Every option the core has.").unwrap();
        let text = f.text();
        assert!(text.contains("format = 1\n# The title.\n#\n# As on the box.\nname = \"Game\""), "{text}");
        assert!(text.contains("# Set apart.\n\n# Repinned.\nbuild = \"a\""), "{text}");
        assert!(text.contains("\n\n[core]\nname"), "{text}");
        assert!(text.contains("\n# Every option the core has.\n[core.options]\n"), "{text}");
        assert_eq!(f.comment(&["name"]).as_deref(), Some("The title.\n\nAs on the box."));
        assert!(f.set_comment(&["core", "nothing"], "x").is_err());
        // Still the same settings.
        assert_eq!(toml::from_str::<toml::Table>(&text).unwrap(), toml::from_str::<toml::Table>(TEXT).unwrap());
    }
}
