//! `segments.lock`: the hashes that playing the project's segments reached (docs/segments.md,
//! "The lock file").
//!
//! A segment file holds what someone authored. What a play of it reached (its start and end
//! hashes, its checkpoints) is kept here instead, one line a segment, each naming the content
//! it was recorded for:
//!
//! ```text
//! dj-lock 1
//! <segment id> <digest> <start frame> <start hash> <end hash> [<frame>:<hash> ...]
//! ```
//!
//! A line applies to its segment only while the segment's digest (`digest`) is the one the
//! line names. So an edit made with any tool, or a merge, can't leave hashes that look
//! recorded for lines they were not recorded for: the line stops applying, and the segment
//! needs play. The file is a set of such lines, and merging two of them is their union.
//!
//! In memory a segment still carries its hashes as header fields (`start-hash`, `end-hash`,
//! `checkpoint`, `start-frame`), which is how the rest of dj reads and records them. This
//! module is the way to and from disk: `Project::open` puts the lines that apply onto the
//! segments, and `Project::save_segment` takes them off again. Drafts and recovery files, in
//! `.local/`, keep the fields in their text.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::format::{Segment, HASH_HEX};
use crate::project::{write_atomic, Project};

pub const FILE: &str = "segments.lock";
/// The first line of the file: the format and its version.
pub const MAGIC: &str = "dj-lock 1";
pub const LOCK_FORMAT: u32 = 1;
/// The first project format (config.toml's `format`) that keeps hashes here. Before it, they
/// were fields of each segment file's header.
pub const SINCE_PROJECT_FORMAT: u32 = 2;
/// How many hex digits of the digest a line carries.
const DIGEST_HEX: usize = 16;
/// A field a line doesn't have.
const NONE: &str = "-";
const COMMENT: &str = "# What playing each segment reached, for the content it was recorded for. dj writes this\n# file (dj verify, or saving in dj-gui): commit it with the segments, and don't edit it. A\n# line that no longer fits its segment is ignored, so after a merge keep both sides' lines.\n";
/// What `.gitattributes` says of the file, so git merges it as the set of lines it is.
pub const GIT_ATTRIBUTE: &str = "segments.lock merge=union";

/// What a play of a segment reached: the header fields that are kept in the lock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recorded {
    /// Frames since power-on at the segment's start. None for a root that starts from a
    /// snapshot: its file names the frame, with the blob.
    pub start_frame: Option<u64>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub checkpoints: Vec<(u64, String)>,
}

impl Recorded {
    /// What `r` carries in its header.
    pub fn of(r: &Segment) -> Recorded {
        Recorded {
            start_frame: if r.get("snapshot").is_some() { None } else { r.get("start-frame").and_then(|f| f.parse().ok()) },
            start: r.get("start-hash").map(String::from),
            end: r.get("end-hash").map(String::from),
            checkpoints: r.checkpoints().unwrap_or_default(),
        }
    }

    /// Nothing a line would hold. (A start frame alone is worked out from the tree, not
    /// reached by playing.)
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none() && self.checkpoints.is_empty()
    }

    /// Puts it into `r`'s header, in place of what was there.
    pub fn put(&self, r: &mut Segment) {
        strip(r);
        if let Some(h) = &self.start {
            r.set("start-hash", h);
        }
        if let Some(h) = &self.end {
            r.set("end-hash", h);
        }
        if let (Some(f), None) = (self.start_frame, r.get("snapshot")) {
            r.set("start-frame", &f.to_string());
        }
        for (f, h) in &self.checkpoints {
            r.add("checkpoint", &format!("{f} {h}"));
        }
    }
}

/// Takes the recorded fields out of `r`'s header. Returns whether it had any.
pub fn strip(r: &mut Segment) -> bool {
    let mut had = false;
    for k in ["start-hash", "end-hash", "checkpoint"] {
        had |= r.get(k).is_some();
        r.remove_all(k);
    }
    // A snapshot root's start frame came with its blob: it is the author's, and stays.
    if r.get("snapshot").is_none() {
        had |= r.get("start-frame").is_some();
        r.remove_all("start-frame");
    }
    had
}

/// Whether two segments are the same to save: the same file, and the same line in the lock.
/// (Their texts may still differ in where the recorded fields sit in the header.)
pub fn same(a: &Segment, b: &Segment) -> bool {
    file_text(a) == file_text(b) && Recorded::of(a) == Recorded::of(b)
}

/// A segment as its file in `segments/` holds it: without what the lock keeps.
pub fn file_text(r: &Segment) -> String {
    let mut r = r.clone();
    strip(&mut r);
    r.to_text()
}

/// What segment `id` plays, as a line names it: its length, the devices in effect at its
/// start, a root's blobs, and each line that can change what the game does (not events or
/// screenshots, which are notes). The definition is part of the lock's format: changing it
/// means a new `dj-lock` version, since every line written before would stop applying.
pub fn digest(col: &Project, id: &str) -> Result<String> {
    digest_of(&col.segments[id], &crate::player::devices_at_start(col, id)?)
}

/// `digest`, of a segment that starts with `devices` in its ports.
pub fn digest_of(r: &Segment, devices: &BTreeMap<u32, u32>) -> Result<String> {
    let mut h = blake3::Hasher::new();
    h.update(MAGIC.as_bytes());
    h.update(format!("\nframes {}\n", r.frames()?).as_bytes());
    for (port, device) in devices {
        h.update(format!("device {port} {device}\n").as_bytes());
    }
    for field in ["snapshot", "sram"] {
        if let Some(b) = r.get(field) {
            h.update(format!("{field} {b}\n").as_bytes());
        }
    }
    for l in r.lines.iter().filter(|l| l.command.changes_state()) {
        // As written, with single spaces: another spelling of the same command is only a
        // line that needs playing again.
        let text = r.line_command_text(l.line_no).unwrap_or_default();
        let words: Vec<&str> = text.split_whitespace().collect();
        h.update(format!("{} {}\n", l.frame, words.join(" ")).as_bytes());
    }
    Ok(h.finalize().to_hex()[..DIGEST_HEX].to_string())
}

/// One line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub digest: String,
    pub recorded: Recorded,
}

impl Entry {
    /// The line for segment `id` as it is in memory. None when it has nothing recorded.
    pub fn of(col: &Project, id: &str) -> Result<Option<Entry>> {
        let recorded = Recorded::of(&col.segments[id]);
        if recorded.is_empty() {
            return Ok(None);
        }
        Ok(Some(Entry { id: id.to_string(), digest: digest(col, id)?, recorded }))
    }

    /// Reads a line. None for anything that isn't one (a comment, a blank line, what a
    /// merge left behind): the file is read for the lines that are.
    fn parse(line: &str) -> Option<Entry> {
        let hash = |w: &str| (w.len() == HASH_HEX && w.bytes().all(|b| b.is_ascii_hexdigit())).then(|| w.to_string());
        let opt = |w: &str, ok: bool| (w == NONE || ok).then_some(());
        let mut words = line.split_whitespace();
        let (id, digest, frame, start, end) = (words.next()?, words.next()?, words.next()?, words.next()?, words.next()?);
        if id.starts_with('#') || digest.len() != DIGEST_HEX || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        opt(frame, frame.parse::<u64>().is_ok())?;
        opt(start, hash(start).is_some())?;
        opt(end, hash(end).is_some())?;
        let mut checkpoints = vec![];
        for w in words {
            let (f, h) = w.split_once(':')?;
            checkpoints.push((f.parse().ok()?, hash(h)?));
        }
        Some(Entry { id: id.to_string(), digest: digest.to_string(), recorded: Recorded { start_frame: frame.parse().ok(), start: hash(start), end: hash(end), checkpoints } })
    }

    fn line(&self) -> String {
        let r = &self.recorded;
        let mut s = format!(
            "{} {} {} {} {}",
            self.id,
            self.digest,
            r.start_frame.map_or(NONE.to_string(), |f| f.to_string()),
            r.start.as_deref().unwrap_or(NONE),
            r.end.as_deref().unwrap_or(NONE)
        );
        for (f, h) in &r.checkpoints {
            s.push_str(&format!(" {f}:{h}"));
        }
        s
    }
}

/// The file: its lines, in the order read. A segment may have several (after a merge that
/// kept both sides'); `apply` uses the one that fits, and the next write leaves that one.
#[derive(Clone, Debug, Default)]
pub struct Lock {
    pub entries: Vec<Entry>,
}

impl Lock {
    pub fn path(root: &Path) -> PathBuf {
        root.join(FILE)
    }

    /// Reads the project's lock. One that isn't there holds nothing.
    pub fn load(root: &Path) -> Result<Lock> {
        let path = Lock::path(root);
        match std::fs::read_to_string(&path) {
            Ok(text) => Lock::parse(&text).with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Lock::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Lock> {
        // A newer lock names its version: say which dj it needs. (A merge can leave the
        // first line anywhere, or twice.)
        for l in text.lines() {
            if let Some(v) = l.trim().strip_prefix("dj-lock ").and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v > LOCK_FORMAT) {
                bail!("this is lock format {v}, written by a newer dj; this dj ({}) reads lock format {LOCK_FORMAT}: update dj", env!("CARGO_PKG_VERSION"));
            }
        }
        Ok(Lock { entries: text.lines().filter_map(Entry::parse).collect() })
    }

    /// The file's text: a line a segment, by id, so one segment's change is one line's.
    pub fn text(&self) -> String {
        let mut lines: Vec<String> = self.entries.iter().map(Entry::line).collect();
        lines.sort();
        lines.dedup();
        format!("{MAGIC}\n{COMMENT}{}", lines.iter().map(|l| format!("{l}\n")).collect::<String>())
    }

    /// Writes the file, or removes it when it would hold nothing. The first time it is
    /// written in a git repository, `.gitattributes` gets its merge rule.
    pub fn save(&self, root: &Path) -> Result<()> {
        let path = Lock::path(root);
        if self.entries.is_empty() {
            return match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e).with_context(|| format!("removing {}", path.display())),
                _ => Ok(()),
            };
        }
        let new = !path.exists();
        write_atomic(&path, &self.text()).with_context(|| format!("writing {}", path.display()))?;
        if new {
            add_git_attribute(root)?;
        }
        Ok(())
    }

    /// Replaces the lines of segment `id` with `entry` (None: it has nothing recorded, or is
    /// gone). The file is read again first, so what another dj wrote for other segments
    /// since this project was opened is kept.
    pub fn update(root: &Path, id: &str, entry: Option<Entry>) -> Result<()> {
        let old = std::fs::read_to_string(Lock::path(root)).ok();
        let mut lock = match &old {
            Some(text) => Lock::parse(text).with_context(|| format!("reading {}", Lock::path(root).display()))?,
            None => Lock::default(),
        };
        lock.entries.retain(|e| e.id != id);
        lock.entries.extend(entry);
        let unchanged = if lock.entries.is_empty() { old.is_none() } else { old.as_deref() == Some(lock.text().as_str()) };
        if !unchanged {
            lock.save(root)?;
        }
        Ok(())
    }

    /// The line of this file that fits segment `id` as it is in `col`.
    pub fn fitting(&self, col: &Project, id: &str) -> Result<Option<&Entry>> {
        if !self.entries.iter().any(|e| e.id == id) {
            return Ok(None);
        }
        let parent_end = col.segments[id].parent().and_then(|p| col.segments.get(p)).and_then(|p| p.get("end-hash"));
        Ok(self.fitting_for(id, &digest(col, id)?, parent_end))
    }

    /// The line that fits a segment with this digest: it names the digest, and of several
    /// that do, the one that starts where the parent ends (else the last, which then shows
    /// as stale).
    pub fn fitting_for(&self, id: &str, digest: &str, parent_end: Option<&str>) -> Option<&Entry> {
        let fits: Vec<&Entry> = self.entries.iter().filter(|e| e.id == id && e.digest == digest).collect();
        fits.iter().rev().find(|e| parent_end.is_some() && e.recorded.start.as_deref() == parent_end).or(fits.last()).copied()
    }

    /// Puts onto each of `segments` (as read from `segments/`, their parents among them)
    /// what its fitting line holds, parents first.
    pub fn apply(&self, ports: &[crate::project::PortConfig], segments: &mut BTreeMap<String, Segment>) -> Result<()> {
        // Root first: a segment's line is chosen by where its parent ends.
        let mut chains: Vec<Vec<String>> = vec![];
        for e in &self.entries {
            if !segments.contains_key(&e.id) || chains.iter().any(|c| c.last() == Some(&e.id)) {
                continue;
            }
            let mut chain = vec![e.id.clone()];
            while let Some(p) = segments.get(chain.last().unwrap()).and_then(|r| r.parent()) {
                // A parent that isn't there, or a loop: the project's own check names it.
                if !segments.contains_key(p) || chain.iter().any(|c| c == p) {
                    break;
                }
                chain.push(p.to_string());
            }
            chain.reverse();
            chains.push(chain);
        }
        chains.sort_by_key(Vec::len);
        for chain in chains {
            let (id, above) = chain.split_last().unwrap();
            let above: Vec<&str> = above.iter().map(String::as_str).collect();
            let digest = digest_of(&segments[id], &crate::player::devices_after_in(ports, segments, &above)?)?;
            let parent_end = above.last().and_then(|p| segments[*p].get("end-hash"));
            if let Some(recorded) = self.fitting_for(id, &digest, parent_end).map(|e| e.recorded.clone()) {
                recorded.put(segments.get_mut(id).unwrap());
            }
        }
        Ok(())
    }
}

/// Adds the lock's merge rule to the project's `.gitattributes`, when the project is in a
/// git repository and no `.gitattributes` from the project's folder up to the repository's
/// speaks of the lock yet.
pub fn add_git_attribute(root: &Path) -> Result<()> {
    let Some(top) = root.ancestors().find(|d| d.join(".git").exists()) else { return Ok(()) };
    let names_lock = |dir: &Path| std::fs::read_to_string(dir.join(".gitattributes")).is_ok_and(|t| t.lines().any(|l| l.split_whitespace().next().is_some_and(|w| w == FILE || w.ends_with(&format!("/{FILE}")))));
    if root.ancestors().take_while(|d| d.starts_with(top)).any(names_lock) {
        return Ok(());
    }
    let path = root.join(".gitattributes");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    std::fs::write(&path, format!("{text}{sep}{GIT_ATTRIBUTE}\n")).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A0: &str = "a0000000000000000000000000000000";
    const A1: &str = "a1000000000000000000000000000000";
    const B1: &str = "b1000000000000000000000000000000";
    const C5: &str = "c5000000000000000000000000000000";

    /// A project on disk with root `a` (which holds B) and `b` below it, nothing recorded.
    fn project(name: &str, format: u32) -> (PathBuf, Project) {
        let dir = std::env::temp_dir().join(format!("dj-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("segments")).unwrap();
        std::fs::write(dir.join("config.toml"), format!("format = {format}\nname = \"t\"\n[rom]\nsha256 = \"\"\nfile = \"t.nes\"\n[core]\nname = \"c\"\nbuild = \"c\"\n[[ports]]\nport = 1\ndevice = \"JOYPAD\"\n[hash]\nregions = [\"RAM\"]\n")).unwrap();
        std::fs::write(dir.join("segments/a.segment"), "dj-segment 1\nid: a\nparent: none\ntitle: boot\nframes: 10\n---\n2 P1 JOYPAD B 1\n").unwrap();
        std::fs::write(dir.join("segments/b.segment"), "dj-segment 1\nid: b\nparent: a\n# a note the author left\nframes: 10\n---\n4 P1 JOYPAD A 1\n").unwrap();
        let col = Project::open(&dir).unwrap();
        (dir, col)
    }

    fn record(col: &mut Project, id: &str, start: &str, end: &str, start_frame: u64) {
        let r = col.segments.get_mut(id).unwrap();
        r.set("start-hash", start);
        r.set("end-hash", end);
        r.set("start-frame", &start_frame.to_string());
    }

    fn file(dir: &Path, id: &str) -> String {
        std::fs::read_to_string(dir.join(format!("segments/{id}.segment"))).unwrap()
    }

    #[test]
    fn lines_read_back_and_what_is_not_a_line_is_passed_over() {
        let e = Entry { id: "b".into(), digest: "0123456789abcdef".into(), recorded: Recorded { start_frame: Some(10), start: Some(A1.into()), end: Some(B1.into()), checkpoints: vec![(5, C5.into()), (7, A0.into())] } };
        assert_eq!(e.line(), format!("b 0123456789abcdef 10 {A1} {B1} 5:{C5} 7:{A0}"));
        assert_eq!(Entry::parse(&e.line()), Some(e.clone()));
        // Edited and not played to its end since: a start and the checkpoints before the edit.
        let part = Entry { id: "a".into(), digest: "fedcba9876543210".into(), recorded: Recorded { start_frame: None, start: Some(A0.into()), end: None, checkpoints: vec![] } };
        assert_eq!(part.line(), format!("a fedcba9876543210 - {A0} -"));
        assert_eq!(Entry::parse(&part.line()), Some(part.clone()));
        // What a merge with conflicts leaves, a hash cut short, a digest that isn't one.
        let text = format!("{MAGIC}\n# a comment\n\n<<<<<<< ours\n{}\n=======\n{}\n>>>>>>> theirs\n{MAGIC}\nb 0123456789abcdef 10 {A1} b1\nb nothex0123456789 10 {A1} {B1}\n", e.line(), part.line());
        let lock = Lock::parse(&text).unwrap();
        assert_eq!(lock.entries, vec![e, part]);
        // Written by id, each line once.
        let twice = Lock { entries: lock.entries.iter().chain(&lock.entries).cloned().collect() };
        assert_eq!(twice.text().lines().filter(|l| !l.starts_with('#')).count(), 3);
        assert!(twice.text().starts_with(&format!("{MAGIC}\n#")) && twice.text().find("\na ").unwrap() < twice.text().find("\nb ").unwrap());
        assert_eq!(Lock::parse(&twice.text()).unwrap().entries.len(), 2);
        let e = format!("{:#}", Lock::parse("dj-lock 2\n").unwrap_err());
        assert!(e.contains("lock format 2") && e.contains("update dj"), "{e}");
    }

    /// The digest is part of the format: a change to what it takes in would make every
    /// line written before stop applying.
    #[test]
    fn the_digest_is_pinned() {
        let (dir, mut col) = project("digest", 2);
        assert_eq!(digest(&col, "a").unwrap(), "fe00ecbd67573591");
        let was = digest(&col, "b").unwrap();
        // Notes, the title and how a command is spaced are no part of it.
        let b = col.segments.get_mut("b").unwrap();
        b.set("title", "renamed");
        b.insert_line(6, "[EVENT] A is down").unwrap();
        b.insert_line(8, "[SCREENSHOT]").unwrap();
        assert_eq!(digest(&col, "b").unwrap(), was);
        // What it plays is: its lines, its length, and the devices it starts with.
        col.segments.get_mut("b").unwrap().insert_line(9, "P1 JOYPAD A 0").unwrap();
        let longer = digest(&col, "b").unwrap();
        assert_ne!(longer, was);
        col.segments.get_mut("b").unwrap().set_frames(12).unwrap();
        assert_ne!(digest(&col, "b").unwrap(), longer);
        let with_pad = digest(&col, "b").unwrap();
        col.segments.get_mut("a").unwrap().insert_line(1, "[DEVICE] P2 MOUSE").unwrap();
        assert_ne!(digest(&col, "b").unwrap(), with_pad);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Saving puts what a play reached in the lock and leaves the segment's file as its
    /// author wrote it; opening puts it back, on the content it was recorded for only.
    #[test]
    fn hashes_are_saved_to_the_lock_and_fit_only_their_content() {
        let (dir, mut col) = project("fit", 2);
        record(&mut col, "a", A0, A1, 0);
        record(&mut col, "b", A1, B1, 10);
        col.segments.get_mut("b").unwrap().add("checkpoint", &format!("5 {C5}"));
        let before = (file(&dir, "a"), file(&dir, "b"));
        col.save_segment("a").unwrap();
        assert!(col.is_as_saved("a") && !col.is_as_saved("b"));
        col.save_segment("b").unwrap();
        assert!(col.is_as_saved("b"));
        // The files are what they were: nothing recorded is in them.
        assert_eq!((file(&dir, "a"), file(&dir, "b")), before);
        let text = std::fs::read_to_string(Lock::path(&dir)).unwrap();
        assert_eq!(text.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>(), vec![MAGIC.to_string(), format!("a {} 0 {A0} {A1}", digest(&col, "a").unwrap()), format!("b {} 10 {A1} {B1} 5:{C5}", digest(&col, "b").unwrap())]);

        let again = Project::open(&dir).unwrap();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        assert_eq!(Recorded::of(&again.segments["b"]), Recorded::of(&col.segments["b"]));
        assert_eq!(again.tree_status("b"), crate::project::Status::Clean);

        // A note added by hand keeps the line; an input changed by hand does not, and nobody
        // had to take a hash out. The segment below then waits, as it does today.
        std::fs::write(dir.join("segments/a.segment"), file(&dir, "a") + "6 [EVENT] B is down\n").unwrap();
        assert_eq!(Project::open(&dir).unwrap().tree_status("b"), crate::project::Status::Clean);
        std::fs::write(dir.join("segments/a.segment"), before.0.replace("2 P1 JOYPAD B 1", "3 P1 JOYPAD B 1")).unwrap();
        let edited = Project::open(&dir).unwrap();
        assert!(Recorded::of(&edited.segments["a"]).is_empty());
        assert_eq!(edited.segments["b"].get("end-hash"), Some(B1));
        assert_eq!(edited.standing("b", None), crate::project::Standing::NeedsPlay(crate::project::Why::Above));
        // Put back, it fits again.
        std::fs::write(dir.join("segments/a.segment"), &before.0).unwrap();
        assert_eq!(Project::open(&dir).unwrap().tree_status("b"), crate::project::Status::Clean);

        // A header that still carries hashes isn't gone by: the lock is.
        std::fs::write(dir.join("segments/a.segment"), before.0.replace("frames: 10\n", &format!("frames: 10\nend-hash: {C5}\n"))).unwrap();
        let odd = Project::open(&dir).unwrap();
        assert_eq!(odd.segments["a"].get("end-hash"), Some(A1));
        assert!(odd.warnings.iter().any(|w| w.contains("segments.lock")), "{:?}", odd.warnings);
        std::fs::write(dir.join("segments/a.segment"), &before.0).unwrap();

        // Saving one segment leaves the others' lines; a segment that goes takes its line,
        // and a lock with nothing in it is no file.
        let mut col = Project::open(&dir).unwrap();
        col.segments.get_mut("b").unwrap().remove_all("end-hash");
        col.save_segment("b").unwrap();
        let text = std::fs::read_to_string(Lock::path(&dir)).unwrap();
        assert!(text.contains(&format!(" {A0} {A1}\n")) && text.contains(&format!(" 10 {A1} - 5:{C5}\n")), "{text}");
        assert_eq!(col.read_saved("b").unwrap().get("end-hash"), None);
        col.segments.remove("b");
        col.delete_segment_file("b").unwrap();
        col.segments.remove("a");
        col.delete_segment_file("a").unwrap();
        assert!(!Lock::path(&dir).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// After a merge that kept both sides' lines, the one that fits is used: the other was
    /// recorded for other lines, or below a parent that ended elsewhere.
    #[test]
    fn of_several_lines_the_one_that_fits_is_used() {
        let (dir, mut col) = project("merge", 2);
        record(&mut col, "a", A0, A1, 0);
        col.save_segment("a").unwrap();
        let d = digest(&col, "b").unwrap();
        let text = std::fs::read_to_string(Lock::path(&dir)).unwrap();
        // Theirs: b as it was under a's earlier ending. Ours: b under a as it ends now.
        // And a line for b's lines as someone else had them.
        std::fs::write(Lock::path(&dir), format!("{text}b {d} 10 {A1} {B1}\nb {d} 10 {C5} {C5}\nb 0000000000000000 10 {A1} {A0}\n")).unwrap();
        let merged = Project::open(&dir).unwrap();
        assert_eq!((merged.segments["b"].get("start-hash"), merged.segments["b"].get("end-hash")), (Some(A1), Some(B1)));
        // No line fits where a ends: b shows as stale, by the last line for its content.
        std::fs::write(Lock::path(&dir), format!("{text}b {d} 10 {A0} {B1}\nb {d} 10 {C5} {C5}\n")).unwrap();
        let stale = Project::open(&dir).unwrap();
        assert_eq!(stale.standing("b", None), crate::project::Standing::NeedsPlay(crate::project::Why::ParentMoved));
        // The next save leaves one line for it.
        let mut merged = merged;
        merged.save_segment("b").unwrap();
        assert_eq!(std::fs::read_to_string(Lock::path(&dir)).unwrap().lines().filter(|l| l.starts_with("b ")).count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A format 1 project, with its hashes in its segments' headers, is read as it is, and
    /// brought to format 2 by the first save: nothing recorded is lost on the way.
    #[test]
    fn a_format_1_project_is_brought_over_by_its_first_save() {
        let (dir, _) = project("upgrade", 1);
        let with = |text: String, fields: &str| text.replace("frames: 10\n", &format!("frames: 10\n{fields}"));
        std::fs::write(dir.join("segments/a.segment"), with(file(&dir, "a"), &format!("start-frame: 0\nstart-hash: {A0}\nend-hash: {A1}\n"))).unwrap();
        std::fs::write(dir.join("segments/b.segment"), with(file(&dir, "b"), &format!("start-frame: 10\nstart-hash: {A1}\nend-hash: {B1}\ncheckpoint: 5 {C5}\n"))).unwrap();
        let mut col = Project::open(&dir).unwrap();
        assert!(!col.keeps_lock() && col.tree_status("b") == crate::project::Status::Clean);
        let was: Vec<Recorded> = ["a", "b"].iter().map(|id| Recorded::of(&col.segments[*id])).collect();
        // Reading wrote nothing.
        assert!(!Lock::path(&dir).exists() && file(&dir, "b").contains("end-hash"));

        // An unsaved edit to b here; a is saved. The move goes by what is saved, so b's
        // file keeps its lines and its line in the lock, and only a's is written anew.
        col.segments.get_mut("b").unwrap().insert_line(7, "P1 JOYPAD A 0").unwrap();
        col.segments.get_mut("b").unwrap().remove_all("end-hash");
        col.segments.get_mut("a").unwrap().set("title", "power on");
        col.save_segment("a").unwrap();
        assert!(col.keeps_lock());
        assert!(std::fs::read_to_string(dir.join("config.toml")).unwrap().starts_with("format = 2\n"));
        for id in ["a", "b"] {
            assert!(!file(&dir, id).contains("-hash") && !file(&dir, id).contains("checkpoint") && !file(&dir, id).contains("start-frame"), "{}", file(&dir, id));
        }
        assert!(file(&dir, "a").contains("title: power on") && file(&dir, "b").contains("# a note the author left") && !file(&dir, "b").contains("7 P1 JOYPAD A 0"));
        let again = Project::open(&dir).unwrap();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        assert_eq!(["a", "b"].iter().map(|id| Recorded::of(&again.segments[*id])).collect::<Vec<_>>(), was);
        // A second time there is nothing to do.
        assert!(!col.upgrade_layout().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A root that starts from a snapshot names the frame it starts at in its own file: the
    /// author gave it, with the blob.
    #[test]
    fn a_snapshot_root_keeps_its_start_frame() {
        let mut r = Segment::new("s", None, "from a state", 5);
        r.set("snapshot", "abcd");
        r.set("start-frame", "120");
        r.set("start-hash", A0);
        r.set("end-hash", A1);
        assert_eq!(Recorded::of(&r), Recorded { start_frame: None, start: Some(A0.into()), end: Some(A1.into()), checkpoints: vec![] });
        let text = file_text(&r);
        assert!(text.contains("start-frame: 120") && !text.contains("hash"), "{text}");
        let mut back = Segment::parse(&text).unwrap();
        Recorded::of(&r).put(&mut back);
        assert!(same(&r, &back));
        assert_eq!(back.get("start-frame"), Some("120"));
    }
}
