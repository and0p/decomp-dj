//! Parser and writer for `.segment` files (docs/segments.md).

use anyhow::{anyhow, bail, Context, Result};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// The first line of a segment file: the format and its version. Files are written with it;
/// the older first lines below are still read.
pub const MAGIC: &str = "dj-segment 1";
/// The segment format version this dj reads and writes.
pub const SEGMENT_FORMAT: u32 = 1;
/// The first lines before `dj-segment 1` (decomp-dj's first name, then `dj-replay`). Still read.
const OLD_MAGICS: [&str; 2] = ["dj-replay 1", "emucov-replay 1"];

/// Hashes are the first 32 hex digits of a BLAKE3 digest (docs/playback.md, "State hashes").
pub const HASH_HEX: usize = 32;

/// A BLAKE3 digest as the format writes it.
pub fn hash_hex(h: &blake3::Hash) -> String {
    h.to_hex()[..HASH_HEX].to_string()
}

/// Reads a hash in the current form or the older `blake3-<64 hex>` one.
pub fn normalize_hash(v: &str) -> String {
    let v = v.trim();
    let v = v.strip_prefix("blake3-").unwrap_or(v);
    if v.len() > HASH_HEX && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        v[..HASH_HEX].to_string()
    } else {
        v.to_string()
    }
}

/// Header fields whose values are hashes (`checkpoint` holds `<frame> <hash>`).
const HASH_FIELDS: [&str; 4] = ["start-hash", "end-hash", "snapshot", "sram"];

/// Header field names from before a rename, and what they are called now.
fn current_key(k: &str) -> &str {
    match k {
        "save" => "snapshot",
        _ => k,
    }
}

fn normalize_field(k: &str, v: &str) -> String {
    if HASH_FIELDS.contains(&k) {
        return normalize_hash(v);
    }
    if k == "checkpoint" {
        if let Some((f, h)) = v.split_once(char::is_whitespace) {
            return format!("{} {}", f.trim(), normalize_hash(h));
        }
    }
    v.to_string()
}

/// Rewrites a file from before the rename into the current form: the first line and
/// the hashes in the header. Everything else stays byte for byte.
pub fn upgrade_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_header = true;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        let (body, cr) = match body.strip_suffix('\r') {
            Some(b) => (b, "\r"),
            None => (body, ""),
        };
        let new = if i == 0 && OLD_MAGICS.contains(&body.trim()) {
            MAGIC.to_string()
        } else if in_header && body.trim() == "---" {
            in_header = false;
            body.to_string()
        } else if in_header && i > 0 {
            match body.split_once(':') {
                Some((k, v)) if !body.trim_start().starts_with('#') => {
                    let key = current_key(k.trim());
                    let nv = normalize_field(key, v.trim());
                    if nv == v.trim() && key == k.trim() { body.to_string() } else { format!("{key}: {nv}") }
                }
                _ => body.to_string(),
            }
        } else {
            body.to_string()
        };
        out.push_str(&new);
        out.push_str(cr);
        out.push_str(nl);
    }
    out
}

// libretro device ids (libretro.h).
pub const DEVICE_NONE: u32 = 0;
pub const DEVICE_JOYPAD: u32 = 1;
pub const DEVICE_MOUSE: u32 = 2;
pub const DEVICE_KEYBOARD: u32 = 3;
pub const DEVICE_LIGHTGUN: u32 = 4;
pub const DEVICE_ANALOG: u32 = 5;
pub const DEVICE_POINTER: u32 = 6;

/// One input value as libretro addresses it: `input_state(port, device, index, id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct InputKey {
    pub port: u32,
    pub device: u32,
    pub index: u32,
    pub id: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Sets a held value. `impulse` values last one frame only (mouse motion).
    Input { key: InputKey, value: i16, impulse: bool },
    Device { port: u32, device: u32 },
    /// `at`: an instruction address (a connector's code region and an offset into it). The
    /// write is then made when the baseline first runs that instruction in the frame, not
    /// before the frame (docs/segments.md#memory-writes).
    Write { region: String, address: u64, bytes: Vec<u8>, at: Option<(String, u64)> },
    Event { text: String, pos: Option<(i32, i32)> },
    Reset,
    Screenshot,
    Rng { name: String, count: u64 },
}

impl Command {
    /// The command as a segment line spells it, without the frame: the inverse of
    /// `parse_body_line` (`[EVENT @12,34] text`, `[WRITE] RAM 0x0451 63 @PRG:0x197`).
    pub fn text(&self) -> String {
        match self {
            Command::Input { key, value, .. } => input_text(*key, *value),
            Command::Device { port, device } => format!("[DEVICE] P{} {}", port + 1, device_name(*device)),
            Command::Write { region, address, bytes, at } => {
                let bytes: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
                let at = at.as_ref().map(|(r, o)| format!(" @{r}:0x{o:X}")).unwrap_or_default();
                format!("[WRITE] {region} 0x{address:X} {}{at}", bytes.join(" "))
            }
            Command::Event { text, pos: Some((x, y)) } => format!("[EVENT @{x},{y}] {}", text.trim()),
            Command::Event { text, pos: None } => format!("[EVENT] {}", text.trim()),
            Command::Reset => "[RESET]".into(),
            Command::Screenshot => "[SCREENSHOT]".into(),
            Command::Rng { name, count } => format!("[RNG] {name} {count}"),
        }
    }

    /// Whether the line can change what the game does: everything but events and
    /// screenshots, which are notes for people and tools. Editing only those keeps every
    /// hash.
    pub fn changes_state(&self) -> bool {
        !matches!(self, Command::Event { .. } | Command::Screenshot)
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub frame: u64,
    pub command: Command,
    /// Its line number in the file when it was read: what errors cite, and what names the
    /// line to `line_command_text` and `replace_line`. Header edits that don't reparse (a
    /// title, a hash) move the file's lines but not this.
    pub line_no: usize,
    /// Index into `body_text`, which header edits don't move.
    body: usize,
}

#[derive(Clone, Debug)]
enum HeaderLine {
    Field(String, String),
    Other(String),
}

#[derive(Clone, Debug)]
pub struct Segment {
    header: Vec<HeaderLine>,
    body_text: Vec<String>,
    pub lines: Vec<Line>,
}

impl Segment {
    pub fn new(id: &str, parent: Option<&str>, title: &str, frames: u64) -> Segment {
        let mut r = Segment { header: vec![], body_text: vec![], lines: vec![] };
        r.set("id", id);
        r.set("parent", parent.unwrap_or("none"));
        if !title.is_empty() {
            r.set("title", title);
        }
        r.set("frames", &frames.to_string());
        r
    }

    pub fn load(path: &Path) -> Result<Segment> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Segment::parse(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Segment> {
        let mut it = text.lines().enumerate();
        let first = it.next().map(|(_, l)| l.trim()).unwrap_or("");
        if first != MAGIC && !OLD_MAGICS.contains(&first) {
            // A newer segment format names its version: say which dj it needs.
            let newer = ["dj-segment ", "dj-replay "].iter().find_map(|m| first.strip_prefix(m)).and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v > SEGMENT_FORMAT);
            match newer {
                Some(v) => bail!("this segment is in segment format {v}, written by a newer dj; this dj ({}) reads segment format {SEGMENT_FORMAT}: update dj", env!("CARGO_PKG_VERSION")),
                None => bail!("first line must be `{MAGIC}`"),
            }
        }
        let mut header = vec![];
        let mut in_body = false;
        let mut body_text = vec![];
        let mut lines = vec![];
        let mut last_frame = 0u64;
        for (n, raw) in it {
            let line_no = n + 1;
            let l = raw.trim_end_matches('\r');
            if !in_body {
                if l.trim() == "---" {
                    in_body = true;
                    continue;
                }
                let t = l.trim();
                if t.is_empty() || t.starts_with('#') {
                    header.push(HeaderLine::Other(l.to_string()));
                    continue;
                }
                let (k, v) = t.split_once(':').ok_or_else(|| anyhow!("line {line_no}: expected `key: value`"))?;
                let key = current_key(k.trim());
                header.push(HeaderLine::Field(key.to_string(), normalize_field(key, v.trim())));
            } else {
                body_text.push(l.to_string());
                let body = body_text.len() - 1;
                let t = l.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                let (frame, command) = parse_body_line(t).with_context(|| format!("line {line_no}: `{t}`"))?;
                if frame < last_frame {
                    bail!("line {line_no}: frame {frame} comes after frame {last_frame}");
                }
                last_frame = frame;
                lines.push(Line { frame, command, line_no, body });
            }
        }
        let r = Segment { header, body_text, lines };
        r.id()?;
        r.frames()?;
        if r.get("parent").is_none() {
            bail!("missing `parent` (use `parent: none` for a root segment)");
        }
        if let Some(last) = r.lines.last() {
            if last.frame >= r.frames()? {
                bail!("line {}: frame {} is past the end (frames: {})", last.line_no, last.frame, r.frames()?);
            }
        }
        Ok(r)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.header.iter().find_map(|h| match h {
            HeaderLine::Field(k, v) if k == key => Some(v.as_str()),
            _ => None,
        })
    }

    pub fn get_all(&self, key: &str) -> Vec<&str> {
        self.header
            .iter()
            .filter_map(|h| match h {
                HeaderLine::Field(k, v) if k == key => Some(v.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Sets a header field, keeping its position if it exists.
    pub fn set(&mut self, key: &str, value: &str) {
        for h in self.header.iter_mut() {
            if let HeaderLine::Field(k, v) = h {
                if k == key {
                    *v = value.to_string();
                    return;
                }
            }
        }
        self.header.push(HeaderLine::Field(key.to_string(), value.to_string()));
    }

    pub fn header_keys(&self) -> Vec<String> {
        self.header
            .iter()
            .filter_map(|h| match h {
                HeaderLine::Field(k, _) => Some(k.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn remove_all(&mut self, key: &str) {
        self.header.retain(|h| !matches!(h, HeaderLine::Field(k, _) if k == key));
    }

    pub fn add(&mut self, key: &str, value: &str) {
        self.header.push(HeaderLine::Field(key.to_string(), value.to_string()));
    }

    pub fn id(&self) -> Result<&str> {
        self.get("id").ok_or_else(|| anyhow!("missing `id`"))
    }

    pub fn parent(&self) -> Option<&str> {
        match self.get("parent") {
            None | Some("none") | Some("") => None,
            Some(p) => Some(p),
        }
    }

    pub fn title(&self) -> &str {
        self.get("title").unwrap_or("")
    }

    pub fn frames(&self) -> Result<u64> {
        let f = self.get("frames").ok_or_else(|| anyhow!("missing `frames`"))?;
        f.parse().map_err(|_| anyhow!("`frames` is not a number: {f}"))
    }

    pub fn checkpoints(&self) -> Result<Vec<(u64, String)>> {
        self.get_all("checkpoint")
            .into_iter()
            .map(|v| {
                let (f, h) = v.split_once(char::is_whitespace).ok_or_else(|| anyhow!("checkpoint needs `<frame> <hash>`"))?;
                Ok((f.trim().parse()?, h.trim().to_string()))
            })
            .collect()
    }

    pub fn is_poked(&self) -> bool {
        self.lines.iter().any(|l| matches!(l.command, Command::Write { .. }))
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        s.push_str(MAGIC);
        s.push('\n');
        for h in &self.header {
            match h {
                HeaderLine::Field(k, v) => {
                    let _ = writeln!(s, "{k}: {v}");
                }
                HeaderLine::Other(o) => {
                    s.push_str(o);
                    s.push('\n');
                }
            }
        }
        s.push_str("---\n");
        for b in &self.body_text {
            s.push_str(b);
            s.push('\n');
        }
        s
    }

    /// Appends body lines (already formatted, frame first).
    /// Replaces every input line for `key` with the given held spans
    /// (`start..end`, end exclusive), keeping all other lines. Used by editors.
    pub fn set_binary_spans(&mut self, key: InputKey, spans: &[(u64, u64)]) -> Result<()> {
        self.set_binary_spans_many(&[(key, spans.to_vec())])
    }

    /// `set_binary_spans` for several inputs at once. A stick's direction (`direction`) is
    /// written as its axis: all the way while held, 0 otherwise.
    pub fn set_binary_spans_many(&mut self, edits: &[(InputKey, Vec<(u64, u64)>)]) -> Result<()> {
        let mut axes: Vec<InputKey> = edits.iter().filter_map(|(k, _)| direction_of(*k).map(|(a, _)| a)).collect();
        axes.sort();
        axes.dedup();
        for axis in axes {
            // Both directions of the axis: as given, or as they are.
            let spans = |positive: bool| {
                let key = direction(axis, positive);
                edits.iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone()).unwrap_or_else(|| self.binary_spans(key))
            };
            let (neg, pos) = (spans(false), spans(true));
            let mut at: Vec<u64> = neg.iter().chain(&pos).flat_map(|(a, b)| [*a, *b]).collect();
            at.sort();
            at.dedup();
            let held = |s: &[(u64, u64)], f: u64| s.iter().any(|(a, b)| *a <= f && f < *b);
            // Where both are held the positive one wins: a stick can't be pushed both ways.
            let values: Vec<(u64, i16)> = at.into_iter().map(|f| (f, if held(&pos, f) { STICK_FULL } else if held(&neg, f) { -STICK_FULL } else { 0 })).collect();
            self.set_values(axis, &values)?;
        }
        let plain: Vec<(InputKey, Vec<(u64, u64)>)> = edits.iter().filter(|(k, _)| direction_of(*k).is_none()).cloned().collect();
        self.set_plain_spans_many(&plain)
    }

    fn set_plain_spans_many(&mut self, edits: &[(InputKey, Vec<(u64, u64)>)]) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        let frames = self.frames()?;
        let mut kept: Vec<(u64, String)> = vec![];
        let mut comments: Vec<String> = vec![];
        for b in &self.body_text {
            let t = b.trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('#') {
                comments.push(b.clone());
                continue;
            }
            let (f, cmd) = parse_body_line(t)?;
            if let Command::Input { key: k, .. } = cmd {
                if edits.iter().any(|(key, _)| *key == k) {
                    continue;
                }
            }
            kept.push((f, b.clone()));
        }
        for (key, spans) in edits {
            let key = *key;
            let mut merged: Vec<(u64, u64)> = vec![];
            let mut sorted: Vec<(u64, u64)> = spans.iter().copied().filter(|(a, b)| b > a && *a < frames).collect();
            sorted.sort();
            for (a, b) in sorted {
                match merged.last_mut() {
                    Some(last) if a <= last.1 => last.1 = last.1.max(b),
                    _ => merged.push((a, b)),
                }
            }
            for (a, b) in merged {
                kept.push((a, format!("{a} {}", input_text(key, 1))));
                if b < frames {
                    kept.push((b, format!("{b} {}", input_text(key, 0))));
                }
            }
        }
        kept.sort_by_key(|(f, _)| *f);
        let mut body = comments;
        body.extend(kept.into_iter().map(|(_, t)| t));
        let mut text = String::new();
        // Re-parse the whole file so line numbers and parsed commands stay in step.
        self.body_text = body;
        text.push_str(&self.to_text());
        *self = Segment::parse(&text)?;
        Ok(())
    }

    /// The values of an input that isn't on/off (a stick's axis), as the frames where it
    /// changes: `(frame, value)`, in order, with no value repeated. It is 0 before the first.
    pub fn values(&self, key: InputKey) -> Vec<(u64, i16)> {
        let mut out: Vec<(u64, i16)> = vec![];
        let mut now = 0;
        for l in &self.lines {
            if let Command::Input { key: k, value, .. } = l.command {
                if k != key || value == now {
                    continue;
                }
                now = value;
                match out.last_mut() {
                    // Two lines on one frame: the later one counts.
                    Some(last) if last.0 == l.frame => last.1 = value,
                    _ => out.push((l.frame, value)),
                }
            }
        }
        out
    }

    /// The value of an input that isn't on/off on frame `f` (`values`).
    pub fn value_at(&self, key: InputKey, f: u64) -> i16 {
        self.values(key).iter().take_while(|(a, _)| *a <= f).last().map_or(0, |v| v.1)
    }

    /// Sets an input that isn't on/off to `v` on frames `[a, b)`; what came after `b` stays
    /// as it was.
    pub fn set_value_range(&mut self, key: InputKey, a: u64, b: u64, v: i16) -> Result<()> {
        let after = self.value_at(key, b);
        let mut values: Vec<(u64, i16)> = self.values(key).into_iter().filter(|(f, _)| *f < a || *f > b).collect();
        values.push((a, v));
        if b < self.frames()? {
            values.push((b, after));
        }
        self.set_values(key, &values)
    }

    /// Replaces every input line for `key` with these values (`values`' form), keeping all
    /// other lines. Used by editors.
    pub fn set_values(&mut self, key: InputKey, values: &[(u64, i16)]) -> Result<()> {
        let frames = self.frames()?;
        let mut kept: Vec<(u64, String)> = vec![];
        let mut comments: Vec<String> = vec![];
        for b in &self.body_text {
            let t = b.trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('#') {
                comments.push(b.clone());
                continue;
            }
            let (f, cmd) = parse_body_line(t)?;
            if matches!(cmd, Command::Input { key: k, .. } if k == key) {
                continue;
            }
            kept.push((f, b.clone()));
        }
        let mut sorted: Vec<(u64, i16)> = values.iter().copied().filter(|(f, _)| *f < frames).collect();
        sorted.sort_by_key(|(f, _)| *f);
        let mut now = 0;
        for (i, (f, v)) in sorted.iter().enumerate() {
            // The last value given for a frame counts, and a value that changes nothing is left out.
            if sorted.get(i + 1).is_some_and(|n| n.0 == *f) || *v == now {
                continue;
            }
            now = *v;
            kept.push((*f, format!("{f} {}", input_text(key, *v))));
        }
        kept.sort_by_key(|(f, _)| *f);
        let mut body = comments;
        body.extend(kept.into_iter().map(|(_, t)| t));
        self.body_text = body;
        // Re-parse the whole file so line numbers and parsed commands stay in step.
        *self = Segment::parse(&self.to_text())?;
        Ok(())
    }

    /// Held spans (`start..end`) of a binary input, worked out from the lines.
    pub fn binary_spans(&self, key: InputKey) -> Vec<(u64, u64)> {
        let frames = self.frames().unwrap_or(0);
        if let Some((axis, positive)) = direction_of(key) {
            // A stick's direction: held while the axis is far enough that way.
            let values = self.values(axis);
            let mut out: Vec<(u64, u64)> = vec![];
            for (i, (f, v)) in values.iter().enumerate() {
                let end = values.get(i + 1).map_or(frames, |n| n.0);
                if (if positive { *v > STICK_HELD } else { *v < -STICK_HELD }) && end > *f {
                    match out.last_mut() {
                        Some(last) if last.1 == *f => last.1 = end,
                        _ => out.push((*f, end)),
                    }
                }
            }
            return out;
        }
        let mut out = vec![];
        let mut open: Option<u64> = None;
        for l in &self.lines {
            if let Command::Input { key: k, value, .. } = l.command {
                if k != key {
                    continue;
                }
                match (open, value != 0) {
                    (None, true) => open = Some(l.frame),
                    (Some(a), false) => {
                        if l.frame > a {
                            out.push((a, l.frame));
                        }
                        open = None;
                    }
                    _ => {}
                }
            }
        }
        if let Some(a) = open {
            out.push((a, frames));
        }
        out
    }

    fn reparse(&mut self) -> Result<()> {
        *self = Segment::parse(&self.to_text())?;
        Ok(())
    }

    /// Index into `body_text` of the line read from file line `line_no`. Not worked out from
    /// the header's length: `set`, `add` and `remove_all` change that without reparsing.
    fn body_index(&self, line_no: usize) -> Option<usize> {
        let i = self.lines.iter().find(|l| l.line_no == line_no)?.body;
        (i < self.body_text.len()).then_some(i)
    }

    /// The command part of a body line (everything after the frame number).
    pub fn line_command_text(&self, line_no: usize) -> Option<String> {
        let t = self.body_text[self.body_index(line_no)?].trim();
        t.split_once(char::is_whitespace).map(|(_, rest)| rest.trim().to_string())
    }

    /// Adds `<frame> <command>` after any lines already on that frame.
    pub fn insert_line(&mut self, frame: u64, command: &str) -> Result<()> {
        let text = format!("{frame} {}", command.trim());
        parse_body_line(&text)?;
        let mut at = None;
        for (i, b) in self.body_text.iter().enumerate() {
            let t = b.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let f = parse_body_line(t)?.0;
            if f <= frame {
                at = Some(i + 1);
            } else if at.is_none() {
                at = Some(i);
                break;
            } else {
                break;
            }
        }
        let at = at.unwrap_or(self.body_text.len());
        let old = self.clone();
        self.body_text.insert(at, text);
        if let Err(e) = self.reparse() {
            *self = old;
            return Err(e);
        }
        Ok(())
    }

    /// Adds `command` on `frame`, after any lines already there. Returns the new line's
    /// number (lines are renumbered by every edit).
    pub fn insert_command(&mut self, frame: u64, command: &Command) -> Result<usize> {
        let text = command.text();
        if text.contains('\n') {
            bail!("a line can't hold a line break");
        }
        self.insert_line(frame, &text)?;
        self.lines.iter().rev().find(|l| l.frame == frame && l.command == *command).map(|l| l.line_no).ok_or_else(|| anyhow!("the new line didn't read back as {text}"))
    }

    /// Replaces a body line's command, keeping its frame, or removes it (None).
    pub fn set_command(&mut self, line_no: usize, command: Option<&Command>) -> Result<()> {
        let text = command.map(Command::text);
        if text.as_ref().is_some_and(|t| t.contains('\n')) {
            bail!("a line can't hold a line break");
        }
        self.replace_line(line_no, text.as_deref())
    }

    /// Moves a body line to `frame` (after the lines already there). Returns its new number.
    pub fn move_line(&mut self, line_no: usize, frame: u64) -> Result<usize> {
        let command = self.lines.iter().find(|l| l.line_no == line_no).map(|l| l.command.clone()).ok_or_else(|| anyhow!("no body line {line_no}"))?;
        let old = self.clone();
        self.replace_line(line_no, None)?;
        match self.insert_command(frame, &command) {
            Ok(n) => Ok(n),
            Err(e) => {
                *self = old;
                Err(e)
            }
        }
    }

    /// Replaces a body line's command (keeping its frame), or removes the line when `command` is None.
    pub fn replace_line(&mut self, line_no: usize, command: Option<&str>) -> Result<()> {
        let i = self.body_index(line_no).ok_or_else(|| anyhow!("no body line {line_no}"))?;
        let old = self.clone();
        match command {
            None => {
                self.body_text.remove(i);
            }
            Some(c) => {
                let frame = parse_body_line(self.body_text[i].trim())?.0;
                let text = format!("{frame} {}", c.trim());
                parse_body_line(&text)?;
                self.body_text[i] = text;
            }
        }
        if let Err(e) = self.reparse() {
            *self = old;
            return Err(e);
        }
        Ok(())
    }

    /// Splits this segment at `frame`. The downstream part (the rest, renumbered from 0)
    /// keeps this id, title and children; the upstream part (frames `0..frame`) gets
    /// `upstream_id`, takes this segment's place under its parent, and becomes the
    /// downstream part's parent. Inputs held across the split are pressed again at frame 0
    /// of the downstream part, since every segment starts with all inputs released.
    /// Hashes: the downstream part keeps the old end-hash and the later checkpoints; the
    /// upstream part keeps the earlier ones. The caller records the hash at the split
    /// as the upstream end-hash and the downstream start-hash.
    pub fn split_at(&self, frame: u64, upstream_id: &str) -> Result<(Segment, Segment)> {
        let frames = self.frames()?;
        if frame == 0 || frame >= frames {
            bail!("can only split inside the segment (1..{frames})");
        }
        let mut held: BTreeMap<InputKey, i16> = BTreeMap::new();
        for l in self.lines.iter().take_while(|l| l.frame < frame) {
            if let Command::Input { key, value, impulse: false } = l.command {
                if value == 0 {
                    held.remove(&key);
                } else {
                    held.insert(key, value);
                }
            }
        }
        let (mut up_body, mut down_body) = (vec![], vec![]);
        for (k, v) in &held {
            down_body.push(format!("0 {}", input_text(*k, *v)));
        }
        for b in &self.body_text {
            let t = b.trim();
            if t.is_empty() || t.starts_with('#') {
                up_body.push(b.clone());
                continue;
            }
            let (f, _) = parse_body_line(t)?;
            if f < frame {
                up_body.push(b.clone());
            } else {
                let rest = t.split_once(char::is_whitespace).map(|(_, r)| r.trim()).unwrap_or("");
                down_body.push(format!("{} {rest}", f - frame));
            }
        }
        let cps = self.checkpoints()?;
        let mut up = self.clone();
        up.body_text = up_body;
        up.set("id", upstream_id);
        up.set("title", &format!("{} (first {frame} frames)", self.title()));
        up.set("frames", &frame.to_string());
        up.remove_all("end-hash");
        up.remove_all("checkpoint");
        for (f, h) in cps.iter().filter(|(f, _)| *f < frame) {
            up.add("checkpoint", &format!("{f} {h}"));
        }
        let mut down = self.clone();
        down.body_text = down_body;
        down.set("parent", upstream_id);
        down.set("frames", &(frames - frame).to_string());
        // Only a root segment starts from blobs; those stay with the upstream part.
        down.remove_all("snapshot");
        down.remove_all("sram");
        down.remove_all("start-hash");
        match self.get("start-frame").and_then(|s| s.parse::<u64>().ok()) {
            Some(sf) => down.set("start-frame", &(sf + frame).to_string()),
            None => down.remove_all("start-frame"),
        }
        down.remove_all("checkpoint");
        for (f, h) in cps.iter().filter(|(f, _)| *f > frame) {
            down.add("checkpoint", &format!("{} {h}", f - frame));
        }
        up.reparse()?;
        down.reparse()?;
        Ok((up, down))
    }

    /// Cuts the segment back to its first `frame` frames: later lines and checkpoints go,
    /// and so does the end hash.
    pub fn truncate_at(&mut self, frame: u64) -> Result<()> {
        let frames = self.frames()?;
        if frame >= frames {
            return Ok(());
        }
        let mut body = vec![];
        for b in &self.body_text {
            let t = b.trim();
            if t.is_empty() || t.starts_with('#') || parse_body_line(t)?.0 < frame {
                body.push(b.clone());
            }
        }
        let cps = self.checkpoints()?;
        self.body_text = body;
        self.set("frames", &frame.to_string());
        self.remove_all("end-hash");
        self.remove_all("checkpoint");
        for (f, h) in cps.iter().filter(|(f, _)| *f < frame) {
            self.add("checkpoint", &format!("{f} {h}"));
        }
        self.reparse()
    }

    /// Adds `frames` frames at the end, with body lines whose frame numbers count from the
    /// start of the chunk. Errors name the chunk's own line numbers.
    pub fn append_chunk(&mut self, text: &str, frames: u64) -> Result<()> {
        let start = self.frames()?;
        let mut added = vec![];
        for (n, raw) in text.lines().enumerate() {
            let t = raw.trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('#') {
                added.push(t.to_string());
                continue;
            }
            let (f, _) = parse_body_line(t).with_context(|| format!("line {}: `{t}`", n + 1))?;
            if f >= frames {
                bail!("line {}: frame {f} is past the end of the chunk ({frames} frames)", n + 1);
            }
            let rest = t.split_once(char::is_whitespace).map(|(_, r)| r.trim()).unwrap_or("");
            added.push(format!("{} {rest}", start + f));
        }
        let old = self.clone();
        self.body_text.extend(added);
        self.set("frames", &(start + frames).to_string());
        self.remove_all("end-hash");
        if let Err(e) = self.reparse() {
            *self = old;
            return Err(e);
        }
        Ok(())
    }

    /// Sets the frame count without touching the lines (which must all be before it).
    pub fn set_frames(&mut self, frames: u64) -> Result<()> {
        if let Some(l) = self.lines.last() {
            if l.frame >= frames {
                bail!("a line at frame {} is past {frames} frames", l.frame);
            }
        }
        self.set("frames", &frames.to_string());
        self.remove_all("end-hash");
        Ok(())
    }

    /// The body text (everything after `---`).
    pub fn body(&self) -> String {
        self.body_text.join("\n")
    }
}

fn parse_num(s: &str) -> Result<u64> {
    let s = s.trim();
    let (digits, radix) = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => (h, 16),
        None => (s, 10),
    };
    u64::from_str_radix(digits, radix).map_err(|_| anyhow!("not a number: {s}"))
}

fn parse_hex(s: &str) -> Result<u64> {
    let s = s.trim();
    let h = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u64::from_str_radix(h, 16).map_err(|_| anyhow!("not a hex number: {s}"))
}

fn parse_value(s: &str) -> Result<i16> {
    let v: i64 = if let Some(h) = s.strip_prefix("0x") { i64::from_str_radix(h, 16)? } else { s.parse()? };
    if !(i16::MIN as i64..=i16::MAX as i64).contains(&v) {
        bail!("value {v} is outside -32768..32767");
    }
    Ok(v as i16)
}

pub fn parse_body_line(t: &str) -> Result<(u64, Command)> {
    let (frame_s, rest) = t.split_once(char::is_whitespace).ok_or_else(|| anyhow!("expected `<frame> <command>`"))?;
    let frame = parse_num(frame_s)?;
    let rest = rest.trim();
    if let Some(after) = rest.strip_prefix('[') {
        let (tag, args) = after.split_once(']').ok_or_else(|| anyhow!("unclosed `[`"))?;
        let args = args.trim();
        let mut tag_words = tag.split_whitespace();
        let name = tag_words.next().unwrap_or("").to_ascii_uppercase();
        let cmd = match name.as_str() {
            "WRITE" => {
                // `@REGION:0xOFFSET`, last: the instruction at which the write is made.
                let mut words: Vec<&str> = args.split_whitespace().collect();
                let at = match words.last().and_then(|w| w.strip_prefix('@')) {
                    Some(place) => {
                        let (r, o) = place.split_once(':').ok_or_else(|| anyhow!("[WRITE] @{place}: expected @REGION:0xOFFSET"))?;
                        if r.trim().is_empty() {
                            bail!("[WRITE] @{place}: expected @REGION:0xOFFSET");
                        }
                        let at = (r.trim().to_ascii_uppercase(), parse_hex(o)?);
                        words.pop();
                        Some(at)
                    }
                    None => None,
                };
                let mut w = words.into_iter();
                let region = w.next().ok_or_else(|| anyhow!("[WRITE] needs a region"))?.to_ascii_uppercase();
                let address = parse_hex(w.next().ok_or_else(|| anyhow!("[WRITE] needs an address"))?)?;
                let bytes = w.map(|b| parse_hex(b).and_then(|v| u8::try_from(v).map_err(|_| anyhow!("byte {b} > 0xFF")))).collect::<Result<Vec<u8>>>()?;
                if bytes.is_empty() {
                    bail!("[WRITE] needs at least one byte");
                }
                Command::Write { region, address, bytes, at }
            }
            "EVENT" => {
                let pos = match tag_words.next() {
                    Some(p) => {
                        let p = p.strip_prefix('@').ok_or_else(|| anyhow!("event position must look like @x,y"))?;
                        let (x, y) = p.split_once(',').ok_or_else(|| anyhow!("event position must look like @x,y"))?;
                        Some((x.parse()?, y.parse()?))
                    }
                    None => None,
                };
                Command::Event { text: args.to_string(), pos }
            }
            "DEVICE" => {
                let mut w = args.split_whitespace();
                let port = parse_port(w.next().ok_or_else(|| anyhow!("[DEVICE] needs a port"))?)?;
                let dev = w.next().ok_or_else(|| anyhow!("[DEVICE] needs a device"))?;
                Command::Device { port, device: device_from_name(dev)? }
            }
            "RESET" => Command::Reset,
            "SCREENSHOT" => Command::Screenshot,
            "RNG" => {
                let mut w = args.split_whitespace();
                let name = w.next().ok_or_else(|| anyhow!("[RNG] needs a name"))?.to_string();
                let count = parse_num(w.next().unwrap_or("1"))?;
                Command::Rng { name, count }
            }
            other => bail!("unknown command [{other}]"),
        };
        return Ok((frame, cmd));
    }
    Ok((frame, parse_input(rest)?))
}

fn parse_port(s: &str) -> Result<u32> {
    let n = s.strip_prefix('P').or_else(|| s.strip_prefix('p')).ok_or_else(|| anyhow!("port must look like P1"))?;
    let n: u32 = n.parse()?;
    if n == 0 {
        bail!("ports start at P1");
    }
    Ok(n - 1)
}

pub fn device_from_name(s: &str) -> Result<u32> {
    Ok(match s.to_ascii_uppercase().as_str() {
        "NONE" => DEVICE_NONE,
        "JOYPAD" => DEVICE_JOYPAD,
        "MOUSE" => DEVICE_MOUSE,
        "KEYBOARD" => DEVICE_KEYBOARD,
        "LIGHTGUN" => DEVICE_LIGHTGUN,
        "ANALOG" => DEVICE_ANALOG,
        "POINTER" => DEVICE_POINTER,
        other => other.parse().map_err(|_| anyhow!("unknown device {other}"))?,
    })
}

/// A device as a `[DEVICE]` line and `[[ports]]` name it: the inverse of `device_from_name`.
pub fn device_name(device: u32) -> String {
    match device {
        DEVICE_NONE => "NONE".into(),
        DEVICE_JOYPAD => "JOYPAD".into(),
        DEVICE_MOUSE => "MOUSE".into(),
        DEVICE_KEYBOARD => "KEYBOARD".into(),
        DEVICE_LIGHTGUN => "LIGHTGUN".into(),
        DEVICE_ANALOG => "ANALOG".into(),
        DEVICE_POINTER => "POINTER".into(),
        other => other.to_string(),
    }
}

pub const JOYPAD: [&str; 16] = ["B", "Y", "SELECT", "START", "UP", "DOWN", "LEFT", "RIGHT", "A", "X", "L", "R", "L2", "R2", "L3", "R3"];

/// A stick pushed all the way.
pub const STICK_FULL: i16 = 32767;
/// Past this, a stick counts as held in a direction (the threshold cores use for a stick
/// that stands for buttons, such as the N64's C buttons on Mupen64Plus-Next).
pub const STICK_HELD: i16 = 0x4000;
const DIR_NEG: u32 = 0x100;
const DIR_POS: u32 = 0x200;

/// One direction of a stick's axis as if it were a button: held while the axis is past
/// `STICK_HELD` that way, and pressing it pushes the axis all the way. Left and up are the
/// negative directions. Editors use these keys for consoles whose buttons a core reads from
/// a stick; they are never written to a file, where the axis's own lines say the same.
pub fn direction(axis: InputKey, positive: bool) -> InputKey {
    InputKey { id: (axis.id & 0xff) | if positive { DIR_POS } else { DIR_NEG }, ..axis }
}

/// The axis and direction of a key made by [`direction`].
pub fn direction_of(key: InputKey) -> Option<(InputKey, bool)> {
    let dir = key.id & (DIR_NEG | DIR_POS);
    (key.device == DEVICE_ANALOG && key.index <= 1 && dir != 0).then(|| (InputKey { id: key.id & 0xff, ..key }, dir == DIR_POS))
}

/// Formats an input line (without the frame number), the inverse of the parser.
pub fn input_text(key: InputKey, value: i16) -> String {
    if let Some((axis, positive)) = direction_of(key) {
        return input_text(axis, if value == 0 { 0 } else if positive { STICK_FULL } else { -STICK_FULL });
    }
    let p = key.port + 1;
    match key.device {
        DEVICE_JOYPAD if (key.id as usize) < JOYPAD.len() && key.index == 0 => format!("P{p} JOYPAD {} {value}", JOYPAD[key.id as usize]),
        DEVICE_MOUSE => match mouse_name(key.id) {
            Some(n) => format!("P{p} MOUSE {n} {value}"),
            None => format!("P{p} RAW {} {} {} {value}", key.device, key.index, key.id),
        },
        DEVICE_ANALOG if key.index <= 1 && key.id <= 1 => format!("P{p} ANALOG {} {} {value}", ["LEFT", "RIGHT"][key.index as usize], ["X", "Y"][key.id as usize]),
        DEVICE_ANALOG if key.index == 2 && (key.id as usize) < JOYPAD.len() => format!("P{p} ANALOG BUTTON {} {value}", JOYPAD[key.id as usize]),
        _ => format!("P{p} RAW {} {} {} {value}", key.device, key.index, key.id),
    }
}

pub fn mouse_name(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "X",
        1 => "Y",
        2 => "LEFT",
        3 => "RIGHT",
        4 => "WHEELUP",
        5 => "WHEELDOWN",
        6 => "MIDDLE",
        7 => "HORIZ_WHEELUP",
        8 => "HORIZ_WHEELDOWN",
        9 => "BUTTON_4",
        10 => "BUTTON_5",
        _ => return None,
    })
}

/// True for inputs that are on/off (buttons and keys), as opposed to axes and positions.
pub fn is_binary(key: InputKey) -> bool {
    match key.device {
        DEVICE_JOYPAD => key.id < 16,
        DEVICE_MOUSE => matches!(key.id, 2 | 3 | 6 | 9 | 10),
        DEVICE_KEYBOARD => true,
        DEVICE_LIGHTGUN => matches!(key.id, 2..=12 | 16),
        DEVICE_ANALOG => direction_of(key).is_some(),
        _ => false,
    }
}

fn joypad_id(s: &str) -> Option<u32> {
    JOYPAD.iter().position(|b| *b == s).map(|i| i as u32)
}

fn lightgun_id(s: &str) -> Option<u32> {
    Some(match s {
        "X" => 0,
        "Y" => 1,
        "TRIGGER" => 2,
        "AUX_A" => 3,
        "AUX_B" => 4,
        "START" => 6,
        "SELECT" => 7,
        "AUX_C" => 8,
        "DPAD_UP" => 9,
        "DPAD_DOWN" => 10,
        "DPAD_LEFT" => 11,
        "DPAD_RIGHT" => 12,
        "SCREEN_X" => 13,
        "SCREEN_Y" => 14,
        "IS_OFFSCREEN" => 15,
        "RELOAD" => 16,
        _ => return None,
    })
}

fn mouse_id(s: &str) -> Option<(u32, bool)> {
    Some(match s {
        "X" => (0, true),
        "Y" => (1, true),
        "LEFT" => (2, false),
        "RIGHT" => (3, false),
        "WHEELUP" => (4, true),
        "WHEELDOWN" => (5, true),
        "MIDDLE" => (6, false),
        "HORIZ_WHEELUP" => (7, true),
        "HORIZ_WHEELDOWN" => (8, true),
        "BUTTON_4" => (9, false),
        "BUTTON_5" => (10, false),
        _ => return None,
    })
}

fn pointer_id(s: &str) -> Option<u32> {
    Some(match s {
        "X" => 0,
        "Y" => 1,
        "PRESSED" => 2,
        "COUNT" => 3,
        "IS_OFFSCREEN" => 15,
        _ => return None,
    })
}

/// RETROK_ key codes for the keys segments are most likely to use.
fn key_id(s: &str) -> Option<u32> {
    if s.len() == 1 {
        let c = s.as_bytes()[0];
        if c.is_ascii_uppercase() {
            return Some((c.to_ascii_lowercase()) as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    if let Some(n) = s.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=15).contains(&n) {
            return Some(281 + n);
        }
    }
    Some(match s {
        "BACKSPACE" => 8,
        "TAB" => 9,
        "RETURN" => 13,
        "ESCAPE" => 27,
        "SPACE" => 32,
        "DELETE" => 127,
        "UP" => 273,
        "DOWN" => 274,
        "RIGHT" => 275,
        "LEFT" => 276,
        "INSERT" => 277,
        "HOME" => 278,
        "END" => 279,
        "PAGEUP" => 280,
        "PAGEDOWN" => 281,
        "RSHIFT" => 303,
        "LSHIFT" => 304,
        "RCTRL" => 305,
        "LCTRL" => 306,
        "RALT" => 307,
        "LALT" => 308,
        _ => return None,
    })
}

fn parse_input(rest: &str) -> Result<Command> {
    let w: Vec<&str> = rest.split_whitespace().collect();
    if w.len() < 3 {
        bail!("input lines look like `P1 JOYPAD A 1`");
    }
    let port = parse_port(w[0])?;
    let dev = w[1].to_ascii_uppercase();
    let up = |i: usize| w.get(i).map(|s| s.to_ascii_uppercase()).ok_or_else(|| anyhow!("missing field"));
    let val = |i: usize| parse_value(w.get(i).ok_or_else(|| anyhow!("missing value"))?);
    let (device, index, id, value, impulse) = match dev.as_str() {
        "JOYPAD" => {
            let b = up(2)?;
            (DEVICE_JOYPAD, 0, joypad_id(&b).ok_or_else(|| anyhow!("unknown joypad button {b}"))?, val(3)?, false)
        }
        "ANALOG" => {
            let stick = up(2)?;
            match stick.as_str() {
                "LEFT" | "RIGHT" => {
                    let axis = up(3)?;
                    let id = match axis.as_str() {
                        "X" => 0,
                        "Y" => 1,
                        _ => bail!("analog axis must be X or Y"),
                    };
                    (DEVICE_ANALOG, if stick == "LEFT" { 0 } else { 1 }, id, val(4)?, false)
                }
                "BUTTON" => {
                    let b = up(3)?;
                    (DEVICE_ANALOG, 2, joypad_id(&b).ok_or_else(|| anyhow!("unknown button {b}"))?, val(4)?, false)
                }
                _ => bail!("analog control must be LEFT, RIGHT or BUTTON"),
            }
        }
        "LIGHTGUN" => {
            let c = up(2)?;
            let id = lightgun_id(&c).ok_or_else(|| anyhow!("unknown lightgun control {c}"))?;
            // X/Y (ids 0,1) are deprecated relative motion: impulses.
            (DEVICE_LIGHTGUN, 0, id, val(3)?, id <= 1)
        }
        "MOUSE" => {
            let c = up(2)?;
            let (id, impulse) = mouse_id(&c).ok_or_else(|| anyhow!("unknown mouse control {c}"))?;
            (DEVICE_MOUSE, 0, id, val(3)?, impulse)
        }
        "POINTER" => {
            // P1 POINTER X 0  or  P1 POINTER 1 X 0
            let (index, at) = match w.get(2).and_then(|s| s.parse::<u32>().ok()) {
                Some(i) => (i, 3),
                None => (0, 2),
            };
            let c = up(at)?;
            (DEVICE_POINTER, index, pointer_id(&c).ok_or_else(|| anyhow!("unknown pointer control {c}"))?, val(at + 1)?, false)
        }
        "KEYBOARD" => {
            let k = up(2)?;
            (DEVICE_KEYBOARD, 0, key_id(&k).ok_or_else(|| anyhow!("unknown key {k}; use RAW for others"))?, val(3)?, false)
        }
        "RAW" => {
            if w.len() < 6 {
                bail!("RAW lines look like `P1 RAW <device> <index> <id> <value>`");
            }
            (parse_num(w[2])? as u32, parse_num(w[3])? as u32, parse_num(w[4])? as u32, val(5)?, false)
        }
        other => bail!("unknown device {other}"),
    };
    Ok(Command::Input { key: InputKey { port, device, index, id }, value, impulse })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_read_back_as_written() {
        let lines = [
            "[EVENT] Boss appears",
            "[EVENT @12,-3] Missile hits",
            "[WRITE] RAM 0x451 63 0A",
            "[WRITE] RAM 0x10 FF @PRG:0x197",
            "[DEVICE] P2 MOUSE",
            "[RESET]",
            "[SCREENSHOT]",
            "[RNG] enemy 3",
            "P1 JOYPAD START 1",
        ];
        for l in lines {
            let (_, c) = parse_body_line(&format!("5 {l}")).unwrap();
            assert_eq!(parse_body_line(&format!("5 {}", c.text())).unwrap().1, c, "{l}");
        }
        assert_eq!(parse_body_line("0 [WRITE] ram 451 63").unwrap().1.text(), "[WRITE] RAM 0x451 63");
        assert!(!parse_body_line("0 [EVENT] x").unwrap().1.changes_state());
        assert!(parse_body_line("0 [WRITE] RAM 0 1").unwrap().1.changes_state());
    }

    #[test]
    fn typed_line_edits() {
        let mut r = Segment::parse("dj-segment 1\nid: a\nparent: none\nframes: 100\n---\n10 P1 JOYPAD A 1\n30 [EVENT] middle\n").unwrap();
        let ev = |t: &str| Command::Event { text: t.into(), pos: None };
        let n = r.insert_command(30, &ev("second")).unwrap();
        assert_eq!(r.line_command_text(n).as_deref(), Some("[EVENT] second"));
        let n = r.move_line(n, 50).unwrap();
        assert_eq!(r.lines.iter().find(|l| l.line_no == n).map(|l| l.frame), Some(50));
        r.set_command(n, Some(&ev("renamed"))).unwrap();
        assert!(r.body().contains("50 [EVENT] renamed"));
        assert!(r.insert_command(1, &ev("two\nlines")).is_err());
        r.set_command(n, None).unwrap();
        assert!(!r.body().contains("renamed"));
    }

    #[test]
    fn first_lines_old_and_newer() {
        // Older first lines are read, and written back as dj-segment 1.
        for old in ["dj-replay 1", "emucov-replay 1"] {
            let r = Segment::parse(&format!("{old}\nid: a\nparent: none\nframes: 1\n---\n")).unwrap();
            assert!(r.to_text().starts_with("dj-segment 1\n"));
        }
        // A newer format says so, naming the version.
        let e = format!("{:#}", Segment::parse("dj-segment 2\nid: a\nparent: none\nframes: 1\n---\n").unwrap_err());
        assert!(e.contains("segment format 2") && e.contains("update dj"), "{e}");
        assert!(format!("{:#}", Segment::parse("hello\n").unwrap_err()).contains("dj-segment 1"));
    }

    #[test]
    fn chunks_append_and_truncate() {
        let mut r = Segment::new("d", Some("p"), "t", 0);
        r.append_chunk("0 P1 JOYPAD A 1\n# comment\n10 P1 JOYPAD A 0", 20).unwrap();
        r.append_chunk("5 P1 JOYPAD RIGHT 1", 10).unwrap();
        assert_eq!(r.frames().unwrap(), 30);
        let frames: Vec<u64> = r.lines.iter().map(|l| l.frame).collect();
        assert_eq!(frames, vec![0, 10, 25]);
        let e = r.append_chunk("3 P1 JOYPAD B 1\n12 P1 JOYPAD B 0", 10).unwrap_err();
        assert!(format!("{e:#}").contains("line 2"), "{e:#}");
        assert_eq!(r.frames().unwrap(), 30, "a failed chunk changes nothing");
        r.truncate_at(12).unwrap();
        assert_eq!(r.frames().unwrap(), 12);
        assert_eq!(r.lines.len(), 2);
        r.truncate_at(40).unwrap();
        assert_eq!(r.frames().unwrap(), 12);
    }

    const SAMPLE: &str = "dj-segment 1
id: 3b8f0f2c-1d44-4c1e-9e55-0d7a3c1b2e90
parent: none
title: Boot
frames: 100
# a comment
---
0 P1 JOYPAD START 1
4 P1 JOYPAD START 0
5 P2 MOUSE X -3
6 P1 ANALOG LEFT X -32768
7 [WRITE] RAM 0x12 13 ff
8 [EVENT @10,20] Title visible
9 [DEVICE] P2 MOUSE
10 P1 RAW 1 0 8 1
";

    #[test]
    fn parses_and_round_trips() {
        let r = Segment::parse(SAMPLE).unwrap();
        assert_eq!(r.id().unwrap(), "3b8f0f2c-1d44-4c1e-9e55-0d7a3c1b2e90");
        assert_eq!(r.parent(), None);
        assert_eq!(r.frames().unwrap(), 100);
        assert_eq!(r.lines.len(), 8);
        assert!(r.is_poked());
        assert_eq!(
            r.lines[0].command,
            Command::Input { key: InputKey { port: 0, device: 1, index: 0, id: 3 }, value: 1, impulse: false }
        );
        assert_eq!(
            r.lines[2].command,
            Command::Input { key: InputKey { port: 1, device: 2, index: 0, id: 0 }, value: -3, impulse: true }
        );
        assert_eq!(r.lines[4].command, Command::Write { region: "RAM".into(), address: 0x12, bytes: vec![0x13, 0xff], at: None });
        // With an instruction address: made when the baseline runs that instruction.
        let w = Segment::parse("dj-segment 1\nid: w\nparent: none\nframes: 20\n---\n7 [WRITE] RAM 0x12 13 ff @prg:0x0197\n").unwrap();
        assert_eq!(w.lines[0].command, Command::Write { region: "RAM".into(), address: 0x12, bytes: vec![0x13, 0xff], at: Some(("PRG".into(), 0x197)) });
        for bad in ["7 [WRITE] RAM 0x12 13 @0x197", "7 [WRITE] RAM 0x12 13 @PRG:zz", "7 [WRITE] RAM 0x12 @PRG:0x197", "7 [WRITE] RAM 0x12 @PRG:0x10 13"] {
            assert!(Segment::parse(&format!("dj-segment 1\nid: w\nparent: none\nframes: 20\n---\n{bad}\n")).is_err(), "{bad}");
        }
        assert_eq!(r.lines[5].command, Command::Event { text: "Title visible".into(), pos: Some((10, 20)) });
        assert_eq!(Segment::parse(&r.to_text()).unwrap().to_text(), r.to_text());
    }

    #[test]
    fn line_text_survives_header_edits() {
        let text = "dj-segment 1\nid: a\nparent: none\nframes: 100\nend-hash: x\n---\n0 P1 JOYPAD DOWN 1\n40 [WRITE] RAM 0x73 00 00 03\n50 P1 JOYPAD DOWN 0\n";
        let mut r = Segment::parse(text).unwrap();
        let write = r.lines[1].line_no;
        // Fewer header lines (an edit drops the end hash), then more (a title, a checkpoint).
        r.remove_all("end-hash");
        assert_eq!(r.line_command_text(write).as_deref(), Some("[WRITE] RAM 0x73 00 00 03"));
        r.set("title", "t");
        r.add("checkpoint", "20 c");
        r.add("checkpoint", "30 d");
        assert_eq!(r.line_command_text(write).as_deref(), Some("[WRITE] RAM 0x73 00 00 03"));
        assert_eq!(r.line_command_text(r.lines[0].line_no).as_deref(), Some("P1 JOYPAD DOWN 1"));
        r.replace_line(write, Some("[WRITE] RAM 0x73 09")).unwrap();
        assert!(r.to_text().contains("\n40 [WRITE] RAM 0x73 09\n50 P1 JOYPAD DOWN 0\n"), "{}", r.to_text());
        assert!(r.to_text().contains("checkpoint: 30 d"));
    }

    #[test]
    fn splits_and_edits_lines() {
        let text = "dj-segment 1\nid: a\nparent: none\nframes: 100\nend-hash: x\ncheckpoint: 20 c20\ncheckpoint: 80 c80\n---\n# note\n0 P1 JOYPAD A 1\n10 P1 JOYPAD RIGHT 1\n30 [EVENT] middle\n60 P1 JOYPAD RIGHT 0\n70 [WRITE] RAM 0x10 01 02\n";
        let r = Segment::parse(text).unwrap();
        let (up, down) = r.split_at(50, "b").unwrap();
        assert_eq!(up.id().unwrap(), "b");
        assert_eq!(up.parent(), None);
        assert_eq!(down.id().unwrap(), "a");
        assert_eq!(up.frames().unwrap(), 50);
        assert_eq!(up.get("end-hash"), None);
        assert_eq!(up.checkpoints().unwrap(), vec![(20, "c20".to_string())]);
        assert_eq!(up.lines.len(), 3);
        assert_eq!(down.parent(), Some("b"));
        assert_eq!(down.frames().unwrap(), 50);
        assert_eq!(down.get("end-hash"), Some("x"));
        assert_eq!(down.checkpoints().unwrap(), vec![(30, "c80".to_string())]);
        // A and RIGHT were held across the split, so they are pressed again at 0.
        let k = |id| InputKey { port: 0, device: DEVICE_JOYPAD, index: 0, id };
        assert_eq!(down.binary_spans(k(8)), vec![(0, 50)]);
        assert_eq!(down.binary_spans(k(7)), vec![(0, 10)]);
        assert!(matches!(down.lines.last().unwrap().command, Command::Write { .. }));
        assert_eq!(down.lines.last().unwrap().frame, 20);

        let mut r = r;
        r.insert_line(30, "[EVENT] second").unwrap();
        let evs: Vec<_> = r.lines.iter().filter(|l| l.frame == 30).collect();
        assert_eq!(evs.len(), 2);
        let ln = evs[1].line_no;
        assert_eq!(r.line_command_text(ln).as_deref(), Some("[EVENT] second"));
        r.replace_line(ln, Some("[EVENT] renamed")).unwrap();
        assert!(r.insert_line(5, "[BOGUS]").is_err());
        let ln = r.lines.iter().find(|l| matches!(&l.command, Command::Event { text, .. } if text == "renamed")).unwrap().line_no;
        r.replace_line(ln, None).unwrap();
        assert_eq!(r.lines.iter().filter(|l| l.frame == 30).count(), 1);
    }

    #[test]
    fn edits_binary_spans() {
        let mut r = Segment::parse(SAMPLE).unwrap();
        let start = InputKey { port: 0, device: DEVICE_JOYPAD, index: 0, id: 3 };
        assert_eq!(r.binary_spans(start), vec![(0, 4)]);
        r.set_binary_spans(start, &[(2, 6), (5, 9), (90, 120)]).unwrap();
        assert_eq!(r.binary_spans(start), vec![(2, 9), (90, 100)]);
        // Other lines survive.
        assert_eq!(r.lines.iter().filter(|l| matches!(l.command, Command::Write { .. })).count(), 1);
        assert!(r.to_text().contains("2 P1 JOYPAD START 1\n"));
        assert!(!r.to_text().contains("100 P1 JOYPAD START 0"));
    }

    #[test]
    fn rejects_bad_files() {
        assert!(Segment::parse("nope").is_err());
        let past_end = SAMPLE.replace("frames: 100", "frames: 5");
        assert!(Segment::parse(&past_end).is_err());
        let unordered = SAMPLE.replace("4 P1 JOYPAD START 0", "0 P1 JOYPAD START 0").replace("0 P1 JOYPAD START 1", "3 P1 JOYPAD START 1");
        assert!(Segment::parse(&unordered).is_err());
        let unknown = SAMPLE.replace("[RESETX]", "").replace("9 [DEVICE] P2 MOUSE", "9 [TELEPORT] P2");
        assert!(Segment::parse(&unknown).is_err());
    }

    #[test]
    fn upgrades_old_files() {
        let h64 = "2f4d".repeat(16);
        let old = format!("emucov-replay 1\r\nid: a\nparent: none\nframes: 10\nend-hash: blake3-{h64}\ncheckpoint: 5 blake3-{h64}\n# end-hash: blake3-keep\n---\n# blake3-{h64}\n");
        let new = upgrade_text(&old);
        let h32 = &h64[..32];
        assert_eq!(new, format!("dj-segment 1\r\nid: a\nparent: none\nframes: 10\nend-hash: {h32}\ncheckpoint: 5 {h32}\n# end-hash: blake3-keep\n---\n# blake3-{h64}\n"));
        // The parser reads the old form the same way.
        let r = Segment::parse(&old).unwrap();
        assert_eq!(r.get("end-hash"), Some(h32));
        assert_eq!(r.checkpoints().unwrap(), vec![(5, h32.to_string())]);
    }

    #[test]
    fn renames_save_to_snapshot() {
        let h = "ab".repeat(16);
        let old = format!("dj-segment 1\nid: a\nparent: none\nframes: 10\nsave: blake3-{h}{h}\n---\n");
        assert_eq!(upgrade_text(&old), format!("dj-segment 1\nid: a\nparent: none\nframes: 10\nsnapshot: {h}\n---\n"));
        let r = Segment::parse(&old).unwrap();
        assert_eq!(r.get("snapshot"), Some(h.as_str()));
        assert!(r.to_text().contains(&format!("snapshot: {h}\n")));
    }

    #[test]
    fn axis_values() {
        let x = InputKey { port: 0, device: DEVICE_ANALOG, index: 0, id: 0 };
        let mut r = Segment::parse("dj-segment 1\nid: a\nparent: none\nframes: 100\n---\n0 P1 JOYPAD A 1\n10 P1 RAW 5 0 0 1200\n20 P1 ANALOG LEFT X 1200\n30 P1 ANALOG LEFT X -32768\n# note\n40 P1 ANALOG LEFT X 0\n").unwrap();
        // The old RAW spelling reads as the same input; a repeated value isn't a change.
        assert_eq!(r.values(x), vec![(10, 1200), (30, -32768), (40, 0)]);
        // Out of order, two values on one frame (the later counts), a repeat (55) and one past the end.
        r.set_values(x, &[(50, 0), (5, 77), (5, 99), (55, 0), (70, -5), (200, 1)]).unwrap();
        assert_eq!(r.values(x), vec![(5, 99), (50, 0), (70, -5)]);
        let text = r.to_text();
        assert!(text.contains("5 P1 ANALOG LEFT X 99") && text.contains("70 P1 ANALOG LEFT X -5") && !text.contains("RAW"), "{text}");
        // Other lines and comments stay.
        assert!(text.contains("0 P1 JOYPAD A 1") && text.contains("# note"));
        assert_eq!(input_text(InputKey { port: 1, device: DEVICE_ANALOG, index: 1, id: 1 }, 3), "P2 ANALOG RIGHT Y 3");
        assert_eq!(input_text(InputKey { port: 0, device: DEVICE_ANALOG, index: 2, id: 12 }, 3), "P1 ANALOG BUTTON L2 3");
        r.set_values(x, &[]).unwrap();
        assert!(r.values(x).is_empty() && !r.to_text().contains("ANALOG"));
        // One frame at a time, as a stick pad sets it: what follows stays.
        r.set_values(x, &[(10, 500)]).unwrap();
        r.set_value_range(x, 20, 21, -7).unwrap();
        assert_eq!(r.values(x), vec![(10, 500), (20, -7), (21, 500)]);
        assert_eq!((r.value_at(x, 9), r.value_at(x, 20), r.value_at(x, 21)), (0, -7, 500));
        r.set_value_range(x, 99, 100, 3).unwrap();
        assert_eq!(r.value_at(x, 99), 3);
    }


    #[test]
    fn stick_directions_as_buttons() {
        let x = InputKey { port: 0, device: DEVICE_ANALOG, index: 1, id: 0 };
        let (left, right) = (direction(x, false), direction(x, true));
        assert_eq!(direction_of(left), Some((x, false)));
        assert_eq!(direction_of(right), Some((x, true)));
        assert_eq!(direction_of(x), None);
        assert!(is_binary(left) && !is_binary(x));
        assert_eq!(input_text(left, 1), "P1 ANALOG RIGHT X -32767");
        assert_eq!(input_text(right, 0), "P1 ANALOG RIGHT X 0");
        let mut r = Segment::parse("dj-segment 1\nid: a\nparent: none\nframes: 100\n---\n10 P1 ANALOG RIGHT X -32767\n20 P1 ANALOG RIGHT X -20000\n30 P1 ANALOG RIGHT X 9000\n40 P1 ANALOG RIGHT X 32767\n").unwrap();
        // Held while far enough that way: two values in a row are one press, and a press
        // that is never let go lasts to the end.
        assert_eq!(r.binary_spans(left), vec![(10, 30)]);
        assert_eq!(r.binary_spans(right), vec![(40, 100)]);
        // Changing one direction keeps the other, and writes the axis all the way or 0.
        r.set_binary_spans(left, &[(5, 8), (60, 70)]).unwrap();
        assert_eq!(r.binary_spans(left), vec![(5, 8)]);
        assert_eq!(r.binary_spans(right), vec![(40, 100)]);
        assert_eq!(r.values(x), vec![(5, -32767), (8, 0), (40, 32767)]);
        // Both at once, with a plain button in the same edit.
        let a = InputKey { port: 0, device: DEVICE_JOYPAD, index: 0, id: 8 };
        r.set_binary_spans_many(&[(right, vec![(50, 55)]), (left, vec![(52, 60)]), (a, vec![(1, 2)])]).unwrap();
        assert_eq!(r.values(x), vec![(50, 32767), (55, -32767), (60, 0)]);
        assert_eq!(r.binary_spans(a), vec![(1, 2)]);
        assert!(!r.to_text().contains("RAW"));
    }

}
