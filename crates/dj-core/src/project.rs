//! A project on disk: config.toml, segments/, blobs/ (docs/segments.md, docs/config.md).

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::format::Segment;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    pub format: u32,
    /// The newest dj that has written the project (docs/config.md#top-level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dj: Option<String>,
    pub name: String,
    pub rom: RomConfig,
    pub core: CoreConfig,
    #[serde(default)]
    pub ports: Vec<PortConfig>,
    pub hash: HashConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tick: Option<TickConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<SymbolsConfig>,
    /// Thresholds for the local database (.agents/_archive/CACHE_PLAN.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<crate::cache::CacheConfig>,
    /// `[[compare]]`: comparison cores that can play beside the baseline (docs/config.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compare: Vec<crate::compare::CompareConfig>,
    /// `[[decoders]]`: decoder plugins (docs/decoders.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decoders: Vec<crate::decode::DecoderConfig>,
}

/// `[mcp]` in .local/local.toml (docs/mcp.md).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct McpLocal {
    /// What `dj mcp` lets an agent do: "query", "draft" or "save".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<String>,
    /// The GUI's MCP menu toggle: show drafts, list sessions, share the view. Off by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gui: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RomConfig {
    pub sha256: String,
    #[serde(default)]
    pub file: String,
    /// true: the game's code and data may be published with the project (homebrew, open
    /// source, a game the author owns), so tools don't warn before making a snapshot.
    /// Missing: not said, and they do. It changes that warning and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shareable: Option<bool>,
}

/// What tools say before they make a snapshot blob, after a first sentence of their own
/// saying what is about to be written (`Project::warns_about_snapshots`).
pub const SNAPSHOT_WARNING: &str = "A snapshot is a copy of the console's memory, which can include the game's code and data. Don't publish it unless you have the right to share the game. To avoid this, start a root segment from a save file, set up the state with memory writes, or use an in-game password. If the game may be shared (homebrew, open source, your own), `shareable = true` under [rom] in config.toml turns this warning off for the project.";

/// `[gui]` in .local/local.toml: what the GUI remembers for this person and project.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GuiLocal {
    /// "Don't show this again" on the warning before a snapshot is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_snapshot_warning: Option<bool>,
    /// Emulation > Track coverage while playing: false, and playing in the GUI doesn't
    /// gather coverage (docs/gui.md#what-playing-stores).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_coverage: Option<bool>,
    /// Emulation > Store snapshots while playing: false, and playing in the GUI doesn't
    /// store snapshots or previews in the database.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_snapshots: Option<bool>,
    /// What both of those were before, the other way up: true is both of them false, for
    /// a local.toml that says neither. Read only; the GUI takes it out when it writes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_playback: Option<bool>,
}

impl GuiLocal {
    /// Whether playing in the GUI gathers coverage.
    pub fn tracks_coverage(&self) -> bool {
        self.track_coverage.unwrap_or(self.light_playback != Some(true))
    }

    /// Whether playing in the GUI stores snapshots and previews in the database.
    pub fn stores_snapshots(&self) -> bool {
        self.store_snapshots.unwrap_or(self.light_playback != Some(true))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CoreConfig {
    pub name: String,
    pub build: String,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PortConfig {
    pub port: u32,
    pub device: String,
    /// What to call this port's inputs, instead of the core's names for them: a control
    /// (`B`, `L2`, `LEFT X`: docs/config.md#ports) and its label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// Controls the console doesn't have, left out of the GUI.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
    /// The whole controller is left out of the GUI (a port the game doesn't read). Like
    /// `hide`, it changes what is shown and nothing that plays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HashConfig {
    pub regions: Vec<String>,
    /// Byte ranges of the regions above that state hashes leave out, as `REGION:0xA-0xB`
    /// (inclusive offsets into the region) or `REGION:0xA`: memory that isn't game state, such
    /// as a framebuffer an emulator's GPU writes into RAM (docs/config.md#hash).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
}

/// Parses the entries of an `exclude` list (`[hash] exclude`, `[cache] exclude`; `what` names
/// it in errors): `REGION:0xSTART-0xEND`, offsets into a memory region with both ends
/// included, or `REGION:0xOFFSET` for one byte. Returns (region, first offset, last offset).
pub fn parse_exclude(list: &[String], what: &str) -> Result<Vec<(String, u64, u64)>> {
    let hex = |t: &str| {
        let t = t.trim();
        u64::from_str_radix(t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t), 16).ok()
    };
    let mut out = vec![];
    for e in list {
        let (region, rest) = e.split_once(':').ok_or_else(|| anyhow!("{what} {e:?}: expected REGION:0xSTART-0xEND"))?;
        let region = region.trim().to_ascii_uppercase();
        if crate::libretro::region_memory_id(&region).is_none() {
            bail!("{what} {e:?}: {region} is not a memory region (RAM, SRAM, VRAM or RTC)");
        }
        let (a, b) = match rest.split_once('-') {
            Some((a, b)) => (a, b),
            None => (rest, rest),
        };
        let start = hex(a).ok_or_else(|| anyhow!("{what} {e:?}: {:?} is not a hex offset", a.trim()))?;
        let end = hex(b).ok_or_else(|| anyhow!("{what} {e:?}: {:?} is not a hex offset", b.trim()))?;
        if end < start {
            bail!("{what} {e:?}: the range ends before it starts");
        }
        out.push((region, start, end));
    }
    Ok(out)
}

/// Whether `range` lies wholly inside the ranges of `within` for its region (which may
/// overlap or touch each other).
pub fn exclude_covers(within: &[(String, u64, u64)], range: &(String, u64, u64)) -> bool {
    let mut spans: Vec<(u64, u64)> = within.iter().filter(|(r, _, _)| *r == range.0).map(|(_, a, b)| (*a, *b)).collect();
    spans.sort();
    // Walk the range from its start, through spans that reach where we have got to.
    let mut at = range.1;
    for (a, b) in spans {
        if a > at {
            break;
        }
        if b >= at {
            if b >= range.2 {
                return true;
            }
            at = b + 1;
        }
    }
    false
}

impl HashConfig {
    /// The `exclude` entries as (region, first offset, last offset), checked: each names a
    /// region that `regions` hashes whole, and doesn't end before it starts.
    pub fn excluded(&self) -> Result<Vec<(String, u64, u64)>> {
        let out = parse_exclude(&self.exclude, "[hash] exclude")?;
        for (region, start, end) in &out {
            if !self.regions.iter().any(|r| r.trim().eq_ignore_ascii_case(region)) {
                bail!("[hash] exclude \"{region}:{start:#X}-{end:#X}\": {region} is not in [hash] regions, so nothing of it is hashed");
            }
        }
        Ok(out)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TickConfig {
    #[serde(default)]
    pub exec: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SymbolsConfig {
    pub file: String,
    /// `ca65-dbg`, `csv`, `splat`, `mesen-mlb`, `ld-map` or `elf` (docs/coverage.md).
    pub format: String,
    /// Bytes before the region's data in the ROM file: 16 for an iNES header. By default 16
    /// for an iNES ROM and 0 otherwise. Subtracted from file offsets (`ca65-dbg`, `splat`,
    /// `ld-map`, `elf`), and skipped when disassembling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rom_header: Option<u64>,
    /// Coverage region the offsets belong to, as the connector names it (default PRG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// CPU address of region offset 0, for formats that give no CPU addresses
    /// (`mesen-mlb`, `csv` without one), so branch targets resolve. For example
    /// 0x8000 for a 32 KB NROM game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_base: Option<u64>,
}

/// The machine-side settings: where the ROM and core live, and preferences. Read with
/// `Project::settings` (config.toml and local.toml layered, docs/config.md#layering),
/// or `load_local` and `save_local` to change local.toml alone.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct LocalConfig {
    /// `path` in local.toml's `[rom]` table. (`rom = "path"`, as dj wrote it before
    /// 2026-11-27, is still read, and becomes the table the next time the file is saved.)
    #[serde(default, deserialize_with = "path_or_table")]
    pub rom: Option<PathBuf>,
    /// `path` in local.toml's `[core]` table (and the older `core = "path"`, likewise).
    #[serde(default, deserialize_with = "path_or_table")]
    pub core: Option<PathBuf>,
    /// false = run without the local database, as the tools did before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database: Option<bool>,
    /// The GUI's in-memory snapshot cache limit, in MB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_memory_mb: Option<u64>,
    /// Overrides config.toml's [cache] on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<crate::cache::CacheConfig>,
    /// `[mcp]`: what `dj mcp` allows, and whether the GUI works with agents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpLocal>,
    /// `[keyboard]`: the GUI's key bindings for recording inputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard: Option<KeyboardLocal>,
    /// `[record]`: the options in the GUI's Record dropdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<RecordLocal>,
    /// `[gui]`: what the GUI remembers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gui: Option<GuiLocal>,
}

/// `rom` and `core` are a table with a `path` key (config.toml's `[rom]` and `[core]`, which
/// hold other keys too), or a bare path, local.toml's older short form.
fn path_or_table<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum P {
        Path(PathBuf),
        Table {
            #[serde(default)]
            path: Option<PathBuf>,
        },
    }
    Ok(match Option::<P>::deserialize(d)? {
        Some(P::Path(p)) => Some(p),
        Some(P::Table { path }) => path,
        None => None,
    })
}

/// The keys `LocalConfig` owns: `save_local` writes these and keeps every other key of
/// local.toml as it is.
const LOCAL_KEYS: [&str; 9] = ["rom", "core", "database", "max_memory_mb", "cache", "mcp", "keyboard", "record", "gui"];

fn read_table(p: &Path) -> Result<toml::Table> {
    if !p.exists() {
        return Ok(toml::Table::new());
    }
    let text = std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", p.display()))
}

/// local.toml's older short `rom = "path"` and `core = "path"` as the tables they stand for.
fn expand_paths(t: &mut toml::Table) {
    for k in ["rom", "core"] {
        if let Some(toml::Value::String(p)) = t.get(k) {
            let mut tab = toml::Table::new();
            tab.insert("path".into(), toml::Value::String(p.clone()));
            t.insert(k.into(), toml::Value::Table(tab));
        }
    }
}

/// Lays `top` over `base`: tables merge key by key, arrays of tables whose entries all have
/// a `name` merge entry by entry on that name, and any other value in `top` replaces the
/// one in `base`.
pub fn merge_toml(base: &mut toml::Table, top: toml::Table) {
    fn named(a: &[toml::Value]) -> bool {
        a.iter().all(|v| v.get("name").is_some_and(|n| n.is_str()))
    }
    for (k, v) in top {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(t)) => merge_toml(b, t),
            (Some(toml::Value::Array(b)), toml::Value::Array(t)) if !b.is_empty() && named(b) && named(&t) => {
                for item in t {
                    let name = item.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
                    match b.iter_mut().find(|x| x.get("name").and_then(|n| n.as_str()) == Some(name.as_str())) {
                        Some(toml::Value::Table(bt)) => {
                            if let toml::Value::Table(it) = item {
                                merge_toml(bt, it);
                            }
                        }
                        _ => b.push(item),
                    }
                }
            }
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// The project format this dj writes (config.toml's `format`), and the newest it reads.
/// Format 2 keeps the hashes that playing reached in segments.lock (`crate::lock`); format 1
/// had them in each segment file's header, and is still read: the first thing dj saves to
/// such a project brings it to format 2 (`Project::upgrade_layout`), as `dj upgrade` does.
pub const PROJECT_FORMAT: u32 = 2;
/// This dj's version.
pub const DJ_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A version as numbers, for comparing ("0.10.2" > "0.9.9"); anything after the numbers
/// (a `-dev` suffix) is ignored.
pub fn version_tuple(v: &str) -> Vec<u64> {
    v.trim().split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// The project's settings at the top level of config.toml (`Config`'s). With `LOCAL_KEYS`,
/// the machine's, these are every setting dj knows: either file may hold any of them.
const PROJECT_KEYS: [&str; 12] = ["format", "dj", "name", "rom", "core", "ports", "hash", "tick", "symbols", "cache", "compare", "decoders"];

/// Checks the project's settings before they're read: Err for a format this dj can't read
/// (a newer one, naming what to do); warnings for a project a newer dj wrote, and for
/// settings this dj doesn't know (a newer dj's, or a typo), which it ignores.
pub fn check_versions(t: &toml::Table) -> Result<Vec<String>> {
    let writer = t.get("dj").and_then(|v| v.as_str());
    match t.get("format").and_then(|v| v.as_integer()) {
        None => bail!("config.toml has no `format` (it should start with `format = {PROJECT_FORMAT}`)"),
        Some(f) if f > PROJECT_FORMAT as i64 => {
            let by = writer.map(|w| format!("dj {w}")).unwrap_or_else(|| "a newer dj".into());
            bail!("this project is in format {f}, written by {by}; this dj ({DJ_VERSION}) reads format {PROJECT_FORMAT} and older: update dj")
        }
        Some(f) if f < 1 => bail!("config.toml has format {f}, which no dj has written"),
        _ => {}
    }
    let mut warnings = vec![];
    if let Some(w) = writer.filter(|w| version_tuple(w) > version_tuple(DJ_VERSION)) {
        warnings.push(format!("this project was last written by dj {w}, newer than this dj ({DJ_VERSION}): settings or features it added may be ignored"));
    }
    let unknown: Vec<&str> = t.keys().map(String::as_str).filter(|k| !PROJECT_KEYS.contains(k) && !LOCAL_KEYS.contains(k)).collect();
    if !unknown.is_empty() {
        warnings.push(format!("config.toml or .local/local.toml has settings this dj doesn't know, which it ignores: {} (from a newer dj, or a typo?)", unknown.join(", ")));
    }
    Ok(warnings)
}

/// Whether a config.toml and a local.toml with these texts would open as a project: both
/// parse, and laid over each other they hold the settings dj reads, each of its type. For
/// checking an edit before it is written.
pub fn check_settings(config: &str, local: &str) -> Result<()> {
    let mut t: toml::Table = toml::from_str(config).context("config.toml")?;
    let mut l: toml::Table = toml::from_str(local).context(".local/local.toml")?;
    expand_paths(&mut l);
    merge_toml(&mut t, l);
    let config: Config = toml::Value::Table(t.clone()).try_into().context("the project's settings")?;
    let _: LocalConfig = toml::Value::Table(t).try_into().context("this machine's settings")?;
    if config.format > PROJECT_FORMAT {
        bail!("format {} is newer than this dj reads ({PROJECT_FORMAT})", config.format);
    }
    Ok(())
}

/// config.toml with .local/local.toml laid over it (docs/config.md#layering).
pub fn layered_table(root: &Path) -> Result<toml::Table> {
    let mut t = read_table(&root.join("config.toml"))?;
    let mut local = read_table(&root.join(".local").join("local.toml"))?;
    expand_paths(&mut local);
    merge_toml(&mut t, local);
    Ok(t)
}

/// `[keyboard]` in .local/local.toml: which key plays each button of the controller being
/// recorded, and the GUI's shortcuts (docs/gui.md#keyboard). Keys are named as the GUI names
/// them ("W", "Space", "ArrowUp"). Once buttons are written, they are the whole set: a
/// button not listed has no key.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct KeyboardLocal {
    /// Joypad button (B, Y, SELECT, START, UP, ...) to key.
    #[serde(default)]
    pub buttons: BTreeMap<String, String>,
    /// Recording: writes the held buttons to the next frame and steps to it (default Enter).
    /// Never Play / pause's key: read on that key, it is the default (the GUI's keymap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Recording: steps back one frame (default Backspace).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewind: Option<String>,
    /// `[keyboard.shortcuts]`: the GUI's actions whose shortcuts aren't dj's own, by name
    /// (`add_event = ["Shift+E"]`; an empty list: no shortcut). Cmd is Ctrl on Windows and
    /// Linux. An action not listed keeps dj's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcuts: BTreeMap<String, Vec<String>>,
}

/// `[record]` in .local/local.toml: the Record dropdown's options.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct RecordLocal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewind_clears: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extend: Option<bool>,
    /// The controller the bindings drive, 0-based (0 = player 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u32>,
}

/// The environment variables that give the ROM and the core in place of
/// .local/local.toml (`Project::settings`).
pub const ROM_ENV: &str = "DJ_ROM";
pub const CORE_ENV: &str = "DJ_CORE";

pub struct Project {
    pub root: PathBuf,
    pub config: Config,
    /// What opening the project found to warn about: written by a newer dj, settings this
    /// dj doesn't know (`check_versions`).
    pub warnings: Vec<String>,
    /// The project's coverage settings (coverage.toml). None: it has no coverage, so none
    /// is gathered, stored or shown (docs/coverage.md).
    pub coverage: Option<crate::annotations::CoverageConfig>,
    /// The decoders this project uses: its `[[decoders]]` plugins, the built-in ones, and any
    /// its core exports (docs/decoders.md).
    pub decoders: crate::decode::Decoders,
    pub segments: BTreeMap<String, Segment>,
    pub paths: HashMap<String, PathBuf>,
    /// Segments loaded from .local/drafts/ (agent drafts, docs/mcp.md#drafts): shown and
    /// playable, but left out of coverage, xref and hydrating everything.
    pub drafts: std::collections::BTreeSet<String>,
}

/// Clean: the segment has an end hash and starts where its parent ends (docs/playback.md,
/// "Clean and dirty"). Anything else, including no end hash yet, is dirty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Clean,
    Dirty,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Clean => "clean",
            Status::Dirty => "dirty",
        }
    }
}

/// What the local database holds for a segment's current content (`cache::local_passes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalPass {
    /// A full pass that ended as the file's end hash says.
    Stored,
    /// A full pass that gathered no coverage, in a project that tracks coverage now.
    NoCoverage,
    /// A full pass that ended differently from the file's end hash.
    Differs,
    /// No full pass of this content.
    Missing,
}

/// The one status tools show for a segment (docs/concepts.md, "Status"): has this machine
/// played this exact content, and did it end as recorded? Worked out from `Status` (the
/// hashes in the files) and `LocalPass` (the local database), never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Its recorded hashes hold, and this machine has a full pass of its current content
    /// that ended as recorded. With no local database to ask: its recorded hashes hold.
    Verified,
    /// Nothing here says how it ends now. Playing it to its end settles it, whatever the reason.
    NeedsPlay(Why),
    /// A pass ended differently from what is recorded: the one status a person decides.
    Changed,
}

/// Why a segment needs playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A segment above it needs playing first: its start can't be trusted until then.
    Above,
    /// No end hash: it is new, or was edited and not played to its end since.
    Unrecorded,
    /// Stale: it starts where its parent no longer ends.
    ParentMoved,
    /// Its hashes hold, but this machine has no full pass of its current content.
    NotPlayedHere,
    /// Its hashes hold and it was played here, but without the coverage the project tracks now.
    NoCoverage,
}

impl Standing {
    pub fn label(self) -> &'static str {
        match self {
            Standing::Verified => "verified",
            Standing::NeedsPlay(_) => "needs play",
            Standing::Changed => "changed",
        }
    }

    /// The reason, for a segment that needs playing.
    pub fn why(self) -> Option<Why> {
        match self {
            Standing::NeedsPlay(w) => Some(w),
            _ => None,
        }
    }
}

impl Why {
    /// A short name, for JSON and lists.
    pub fn label(self) -> &'static str {
        match self {
            Why::Above => "waiting",
            Why::Unrecorded => "unrecorded",
            Why::ParentMoved => "stale",
            Why::NotPlayedHere => "not played here",
            Why::NoCoverage => "no coverage",
        }
    }

    /// One sentence for a person.
    pub fn sentence(self) -> &'static str {
        match self {
            Why::Above => "a segment above it needs playing first",
            Why::Unrecorded => "no end hash is recorded yet (new, or edited since it last played to its end)",
            Why::ParentMoved => "it starts where its parent no longer ends",
            Why::NotPlayedHere => "its hashes are recorded, but this machine hasn't played it in full",
            Why::NoCoverage => "it was played here before the project tracked coverage",
        }
    }
}

impl Project {
    pub fn open(root: &Path) -> Result<Project> {
        // An absolute root, so every path made from it (settings, segments, the database) is
        // the same whatever the working directory, and joining one again can't double it.
        // (`absolute`, not `canonicalize`: no symlinks resolved, no `\\?\` prefix on Windows.)
        let root = &std::path::absolute(root).with_context(|| format!("the project folder {}", root.display()))?;
        // The local folder used to be `.emucov`; move it to `.local` the first time.
        let (old, new) = (root.join(".emucov"), root.join(".local"));
        if old.is_dir() && !new.exists() {
            std::fs::rename(&old, &new).with_context(|| format!("moving {} to {}", old.display(), new.display()))?;
            // Keep it ignored: a project's .gitignore that names .emucov/ gets .local/ instead.
            let gi = root.join(".gitignore");
            if let Ok(text) = std::fs::read_to_string(&gi) {
                if text.lines().any(|l| l.trim() == ".emucov/" || l.trim() == ".emucov") && !text.lines().any(|l| l.trim().trim_end_matches('/') == ".local") {
                    let fixed: Vec<String> = text.lines().map(|l| if l.trim().trim_end_matches('/') == ".emucov" { ".local/".to_string() } else { l.to_string() }).collect();
                    std::fs::write(&gi, fixed.join("\n") + "\n")?;
                }
            }
        }
        // Before the layout change: collection.toml and replays/<id>.replay.
        let (old_cfg, cfg_path) = (root.join("collection.toml"), root.join("config.toml"));
        if old_cfg.is_file() && !cfg_path.exists() {
            std::fs::rename(&old_cfg, &cfg_path).with_context(|| format!("moving {} to {}", old_cfg.display(), cfg_path.display()))?;
        }
        let (old_dir, dir) = (root.join("replays"), root.join("segments"));
        if old_dir.is_dir() && !dir.exists() {
            std::fs::rename(&old_dir, &dir).with_context(|| format!("moving {} to {}", old_dir.display(), dir.display()))?;
        }
        if dir.is_dir() {
            for entry in std::fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.extension().and_then(|e| e.to_str()) == Some("replay") {
                    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
                    let new = path.with_extension(SEGMENT_EXT);
                    std::fs::write(&new, crate::format::upgrade_text(&text))?;
                    std::fs::remove_file(&path)?;
                }
            }
        }
        if !cfg_path.is_file() {
            bail!("reading {}: no such file", cfg_path.display());
        }
        // Every setting may be in either file; local.toml's win. The format is checked
        // first: a project from a newer dj would only fail to read as settings.
        let table = layered_table(root)?;
        let mut warnings = check_versions(&table)?;
        let config: Config = toml::Value::Table(table).try_into().with_context(|| format!("reading the settings in {} and .local/local.toml", cfg_path.display()))?;
        warnings.extend(crate::controls::check(&config.ports));
        config.hash.excluded().with_context(|| format!("reading the settings in {} and .local/local.toml", cfg_path.display()))?;
        let mut segments = BTreeMap::new();
        let mut paths = HashMap::new();
        if dir.is_dir() {
            for entry in std::fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.extension().and_then(|e| e.to_str()) != Some(SEGMENT_EXT) {
                    continue;
                }
                let r = Segment::load(&path)?;
                let id = r.id()?.to_string();
                if path.file_stem().and_then(|s| s.to_str()) != Some(id.as_str()) {
                    bail!("{} has id {id}; the file must be named {id}.{SEGMENT_EXT}", path.display());
                }
                paths.insert(id.clone(), path);
                segments.insert(id, r);
            }
        }
        let mut coverage = crate::annotations::CoverageConfig::load(root)?;
        if coverage.is_none() && (root.join(crate::annotations::OLD_FILE).exists() || !config.symbols.is_empty()) {
            // A project from before coverage.toml, which all had coverage.
            coverage = Some(crate::annotations::CoverageConfig { legacy: true, ..Default::default() });
            warnings.push(format!("this project has symbol maps or annotations.toml but no {0}, which is what turns coverage on now: it is on as before, and `dj upgrade` writes {0} (docs/coverage.md)", crate::annotations::FILE));
        }
        let mut c = Project { root: root.to_path_buf(), config, warnings, coverage, segments, paths, drafts: Default::default(), decoders: crate::decode::Decoders::built_in() };
        c.decoders = crate::decode::Decoders::load(&c)?;
        c.check_tree()?;
        if c.keeps_lock() {
            // What a play reached is in segments.lock. A header that has it too (a file
            // from a format 1 project, or one written by hand) is not what dj goes by.
            let in_headers: Vec<String> = c.segments.iter_mut().filter_map(|(id, r)| crate::lock::strip(r).then(|| id[..8.min(id.len())].to_string())).collect();
            if !in_headers.is_empty() {
                c.warnings.push(format!("{} segment file(s) have recorded hashes in their header ({}), which this project keeps in {} instead: they are ignored, and go when the segment is next saved", in_headers.len(), in_headers.join(", "), crate::lock::FILE));
            }
            crate::lock::Lock::load(root)?.apply(&c.config.ports, &mut c.segments)?;
        }
        c.upgrade_blob_names()?;
        Ok(c)
    }

    fn check_tree(&self) -> Result<()> {
        for (id, r) in &self.segments {
            if let Some(p) = r.parent() {
                if !self.segments.contains_key(p) {
                    bail!("segment {id} names parent {p}, which is not in segments/");
                }
            }
            // Cycle check.
            let mut seen = vec![id.as_str()];
            let mut cur = r.parent();
            while let Some(p) = cur {
                if seen.contains(&p) {
                    bail!("segment {id} has a parent loop");
                }
                seen.push(p);
                // An ancestor missing further up: its child may not have had its turn above.
                let Some(up) = self.segments.get(p) else {
                    bail!("segment {} names parent {p}, which is not in segments/", seen[seen.len() - 2]);
                };
                cur = up.parent();
            }
            if r.parent().is_some() && (r.get("snapshot").is_some() || r.get("sram").is_some()) {
                bail!("segment {id} has a parent, so it cannot also name `snapshot` or `sram` (only root segments start from blobs)");
            }
        }
        Ok(())
    }

    pub fn local_dir(&self) -> PathBuf {
        self.root.join(".local")
    }

    /// Whether the project has coverage (coverage.toml): gathered as segments play, kept
    /// in the local database, and shown.
    pub fn coverage_on(&self) -> bool {
        self.coverage.is_some()
    }

    /// The connector's regions coverage is gathered of (coverage.toml's `regions`). Empty:
    /// all it reports.
    pub fn coverage_regions(&self) -> &[String] {
        self.coverage.as_ref().map_or(&[], |c| c.regions.as_slice())
    }

    /// An error for a command that reads coverage, in a project that has none.
    pub fn need_coverage(&self) -> Result<()> {
        if self.coverage_on() {
            return Ok(());
        }
        bail!("this project doesn't track coverage: it has no {0}. `dj coverage on` writes one; the segments then need a `dj verify` to gather it (docs/coverage.md)", crate::annotations::FILE)
    }

    /// Turns coverage on by writing coverage.toml, if the project has none: from
    /// annotations.toml when it has one (whose entries it takes, the file then removed),
    /// else with only the header. Returns whether it wrote the file.
    pub fn write_coverage_file(&mut self) -> Result<bool> {
        use crate::annotations::{CoverageConfig, FILE, HEADER, OLD_FILE};
        let path = self.root.join(FILE);
        if path.exists() {
            return Ok(false);
        }
        let old = self.root.join(OLD_FILE);
        if old.exists() {
            let text = std::fs::read_to_string(&old).with_context(|| format!("reading {}", old.display()))?;
            std::fs::write(&path, format!("{HEADER}\n{text}"))?;
            match CoverageConfig::load(&self.root).and_then(|c| crate::annotations::Annotations::load(&self.root).map(|_| c)) {
                Ok(c) => self.coverage = c,
                Err(e) => {
                    std::fs::remove_file(&path)?;
                    return Err(e.context(format!("{OLD_FILE} didn't read as {FILE}, so it was left as it was")));
                }
            }
            std::fs::remove_file(&old)?;
        } else {
            std::fs::write(&path, HEADER)?;
            self.coverage = CoverageConfig::load(&self.root)?;
        }
        self.warnings.retain(|w| !w.contains("`dj upgrade` writes"));
        Ok(true)
    }

    /// Turns coverage off: removes coverage.toml. Not for one with annotations in it, nor
    /// for a project whose symbol maps or annotations.toml still turn it on.
    pub fn remove_coverage_file(&mut self) -> Result<()> {
        use crate::annotations::{Annotations, FILE, OLD_FILE};
        if self.root.join(OLD_FILE).exists() || !self.config.symbols.is_empty() {
            bail!("coverage is on while the project has symbol maps ([[symbols]] in config.toml) or {OLD_FILE}: take those out first");
        }
        let path = self.root.join(FILE);
        if path.exists() {
            if !Annotations::load(&self.root)?.is_empty() || self.coverage.as_ref().is_some_and(|c| !c.include.is_empty()) {
                bail!("{FILE} has annotations in it: delete the file yourself if you mean to lose them");
            }
            std::fs::remove_file(&path)?;
        }
        self.coverage = None;
        Ok(())
    }

    /// The machine-side settings in effect: config.toml's, with local.toml's on top.
    /// Relative `rom` and `core` paths are taken from the project folder.
    /// The settings: config.toml under .local/local.toml, with the ROM and the core from
    /// `DJ_ROM` and `DJ_CORE` when those are set (for CI: docs/ci.md). Those win over
    /// local.toml, and are never written into it (`load_local` and `save_local` don't see
    /// them). A relative path in them is from the working directory.
    pub fn settings(&self) -> Result<LocalConfig> {
        let mut s: LocalConfig = toml::Value::Table(layered_table(&self.root)?).try_into().context("reading the settings in config.toml and .local/local.toml")?;
        if let Some(p) = s.rom.as_mut().filter(|p| p.is_relative()) {
            *p = self.root.join(&*p);
        }
        if let Some(p) = s.core.as_mut() {
            *p = crate::platform::project_core(&self.root, p);
        }
        for (var, slot) in [(ROM_ENV, &mut s.rom), (CORE_ENV, &mut s.core)] {
            if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
                let p = PathBuf::from(v);
                *slot = Some(if p.is_relative() { std::env::current_dir()?.join(p) } else { p });
            }
        }
        Ok(s)
    }

    /// local.toml alone, to change and write back with `save_local`.
    pub fn load_local(&self) -> Result<LocalConfig> {
        let p = self.local_dir().join("local.toml");
        if !p.exists() {
            return Ok(LocalConfig::default());
        }
        Ok(toml::from_str(&std::fs::read_to_string(&p)?)?)
    }

    /// Adds a symbol map: a `[[symbols]]` entry for `file`, appended to config.toml so the
    /// rest of the file stays as written, and to `self.config`. The format comes from the
    /// file's name (`analysis::known_format`). Nothing is copied: the entry names the file by
    /// its path from the project's folder (`scaffold::path_from`), as `dj init --symbols` and
    /// the settings window do. Returns the entry.
    pub fn add_symbol_map(&mut self, file: &Path) -> Result<SymbolsConfig> {
        let format = crate::analysis::known_format(file).ok_or_else(|| {
            anyhow!("can't tell the format of {} from its name: name it .dbg, .mlb, .map, .elf, .csv or symbol_addrs.txt, or add the [[symbols]] entry to config.toml by hand", file.display())
        })?;
        let rel = crate::scaffold::path_from(&self.root, file)?;
        if self.config.symbols.iter().any(|s| s.file == rel) {
            bail!("{rel} is already a symbol map of this project");
        }
        let cfg_path = self.root.join("config.toml");
        let old = std::fs::read_to_string(&cfg_path).with_context(|| format!("reading {}", cfg_path.display()))?;
        let mut text = old.clone();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("\n[[symbols]]\nfile = {}\nformat = {}\n", toml::Value::String(rel.clone()), toml::Value::String(format.into())));
        std::fs::write(&cfg_path, &text)?;
        let config: Result<Config> = toml::Value::Table(layered_table(&self.root)?).try_into().map_err(anyhow::Error::from);
        match config {
            Ok(c) => {
                let entry = c.symbols.iter().find(|s| s.file == rel).cloned().ok_or_else(|| anyhow!("the new [[symbols]] entry didn't read back"));
                match entry {
                    Ok(e) => {
                        self.config.symbols = c.symbols;
                        // A symbol map is for coverage: the project tracks it from here on.
                        self.write_coverage_file()?;
                        Ok(e)
                    }
                    Err(e) => {
                        std::fs::write(&cfg_path, &old)?;
                        Err(e)
                    }
                }
            }
            Err(e) => {
                std::fs::write(&cfg_path, &old)?;
                Err(e.context("config.toml didn't read back with the new [[symbols]] entry, so it was left as it was"))
            }
        }
    }

    /// Writes the keys `LocalConfig` owns into local.toml (removing those it leaves unset),
    /// and keeps every other key there, such as project settings overridden on this machine.
    pub fn save_local(&self, local: &LocalConfig) -> Result<()> {
        // Key by key, so the comments and the layout of a local.toml kept by hand stay.
        let mut file = crate::tomlfile::TomlFile::open(&self.local_dir().join("local.toml"))?;
        let new = toml::Table::try_from(local)?;
        for k in LOCAL_KEYS {
            let v = new.get(k);
            // The ROM and the core are `path` in a `[rom]` or `[core]` table, as in
            // config.toml, and the table keeps its other keys. An older `rom = "path"`
            // becomes the table here.
            if k == "rom" || k == "core" {
                if file.get(&[k]).is_some_and(|old| !old.is_table()) {
                    file.remove(&[k]);
                }
                match v {
                    Some(v) => file.set(&[k, "path"], v)?,
                    None => {
                        file.remove(&[k, "path"]);
                    }
                }
                continue;
            }
            match v {
                Some(v) => file.set(&[k], v)?,
                None => {
                    file.remove(&[k]);
                }
            }
        }
        file.save()
    }

    pub fn children(&self, id: Option<&str>) -> Vec<&str> {
        let mut v: Vec<&str> = self.segments.iter().filter(|(_, r)| r.parent() == id).map(|(k, _)| k.as_str()).collect();
        v.sort_by_key(|k| (self.segments[*k].title().to_string(), k.to_string()));
        v
    }

    /// `id` and every segment below it, parents before children. Empty if there is no `id`.
    pub fn subtree(&self, id: &str) -> Vec<&str> {
        let Some((k, _)) = self.segments.get_key_value(id) else { return vec![] };
        let mut out = vec![k.as_str()];
        let mut i = 0;
        while i < out.len() {
            let kids = self.children(Some(out[i]));
            out.extend(kids);
            i += 1;
        }
        out
    }

    /// Segments from the root down to `id`, inclusive.
    pub fn chain(&self, id: &str) -> Result<Vec<&str>> {
        let mut out = vec![];
        let mut cur = Some(self.resolve(id)?);
        while let Some(c) = cur {
            out.push(c);
            cur = self.segments[c].parent();
        }
        out.reverse();
        Ok(out)
    }

    /// Accepts a full id or a unique prefix.
    pub fn resolve<'a>(&'a self, id: &str) -> Result<&'a str> {
        if let Some((k, _)) = self.segments.get_key_value(id) {
            return Ok(k.as_str());
        }
        let m: Vec<&str> = self.segments.keys().filter(|k| k.starts_with(id)).map(|k| k.as_str()).collect();
        match m.len() {
            1 => Ok(m[0]),
            0 => Err(anyhow!("no segment with id {id}")),
            _ => Err(anyhow!("id prefix {id} matches {} segments", m.len())),
        }
    }

    /// Depth-first order, roots first.
    pub fn tree_order(&self) -> Vec<(&str, usize)> {
        let mut out = vec![];
        fn walk<'a>(c: &'a Project, id: Option<&str>, depth: usize, out: &mut Vec<(&'a str, usize)>) {
            for ch in c.children(id) {
                out.push((ch, depth));
                walk(c, Some(ch), depth + 1, out);
            }
        }
        walk(self, None, 0, &mut out);
        out
    }

    /// Status worked out from hashes alone (docs/playback.md, "Clean and dirty").
    pub fn status(&self, id: &str) -> Status {
        let r = &self.segments[id];
        if let (Some(p), Some(start)) = (r.parent(), r.get("start-hash")) {
            match self.segments[p].get("end-hash") {
                Some(pe) if pe != start => return Status::Dirty,
                None => return Status::Dirty,
                _ => {}
            }
        }
        if r.get("end-hash").is_none() {
            Status::Dirty
        } else {
            Status::Clean
        }
    }

    /// Like `status`, but a segment below a dirty one is dirty too: its start
    /// state can no longer be trusted until the branch above is re-verified.
    pub fn tree_status(&self, id: &str) -> Status {
        let s = self.status(id);
        if s == Status::Dirty {
            return s;
        }
        match self.segments[id].parent() {
            Some(p) if self.tree_status(p) == Status::Dirty => Status::Dirty,
            _ => s,
        }
    }

    /// The status to show for `id` (`Standing`). `local` is what the local database holds
    /// for its current content, or None when there is no database to ask: then recorded
    /// hashes that hold are all there is to go on, and the segment is verified.
    pub fn standing(&self, id: &str, local: Option<LocalPass>) -> Standing {
        if self.tree_status(id) == Status::Dirty {
            let r = &self.segments[id];
            let why = if r.parent().is_some_and(|p| self.tree_status(p) == Status::Dirty) {
                Why::Above
            } else if r.get("end-hash").is_none() {
                Why::Unrecorded
            } else {
                Why::ParentMoved
            };
            return Standing::NeedsPlay(why);
        }
        match local {
            None | Some(LocalPass::Stored) => Standing::Verified,
            Some(LocalPass::Differs) => Standing::Changed,
            Some(LocalPass::NoCoverage) => Standing::NeedsPlay(Why::NoCoverage),
            Some(LocalPass::Missing) => Standing::NeedsPlay(Why::NotPlayedHere),
        }
    }

    pub fn drafts_dir(&self) -> PathBuf {
        self.root.join(".local").join("drafts")
    }

    pub fn is_draft(&self, id: &str) -> bool {
        self.drafts.contains(id)
    }

    /// Adds the drafts in .local/drafts/ (again: drafts loaded before are replaced, and
    /// drafts whose file is gone are dropped). Returns the ids that are new or changed.
    pub fn load_drafts(&mut self) -> Result<Vec<String>> {
        let mut seen = std::collections::BTreeSet::new();
        let mut changed = vec![];
        if let Ok(rd) = std::fs::read_dir(self.drafts_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some(SEGMENT_EXT) {
                    continue;
                }
                let Ok(r) = Segment::load(&p) else { continue };
                let Ok(id) = r.id().map(String::from) else { continue };
                if self.segments.contains_key(&id) && !self.drafts.contains(&id) {
                    continue; // a segment with that id exists: the draft was saved already
                }
                if self.segments.get(&id).map(|o| o.to_text()) != Some(r.to_text()) {
                    changed.push(id.clone());
                }
                self.segments.insert(id.clone(), r);
                self.paths.insert(id.clone(), p);
                seen.insert(id);
            }
        }
        let gone: Vec<String> = self.drafts.difference(&seen).cloned().collect();
        for id in gone {
            self.segments.remove(&id);
            self.paths.remove(&id);
            changed.push(id);
        }
        self.drafts = seen;
        Ok(changed)
    }

    /// Turns a draft into a segment: drops its `draft-*` fields and moves its file to
    /// segments/. Its hashes are not recorded here (play it and accept them).
    pub fn draft_to_segment(&mut self, id: &str) -> Result<()> {
        if !self.drafts.contains(id) {
            bail!("{id} is not a draft");
        }
        if let Some(p) = self.segments[id].parent() {
            if self.drafts.contains(p) {
                bail!("its parent is a draft too: save that one first");
            }
        }
        let old = self.paths.remove(id);
        let r = self.segments.get_mut(id).unwrap();
        let keys: Vec<String> = r.header_keys().into_iter().filter(|k| k.starts_with("draft-")).collect();
        for k in keys {
            r.remove_all(&k);
        }
        self.drafts.remove(id);
        self.save_segment(id)?;
        if let Some(o) = old {
            let _ = std::fs::remove_file(o);
        }
        Ok(())
    }

    /// Whether the project keeps recorded hashes in segments.lock (format 2 on), not in
    /// each segment file's header (format 1).
    pub fn keeps_lock(&self) -> bool {
        self.config.format >= crate::lock::SINCE_PROJECT_FORMAT
    }

    /// Writes segment `id`: its file, and in `segments/` its line of segments.lock (what a
    /// play of it reached is no part of its file). A draft's file, in `.local/drafts/`,
    /// keeps everything in its header.
    pub fn save_segment(&mut self, id: &str) -> Result<()> {
        let path = self.paths.get(id).cloned().unwrap_or_else(|| self.root.join("segments").join(format!("{id}.{SEGMENT_EXT}")));
        std::fs::create_dir_all(path.parent().unwrap())?;
        if path.starts_with(self.drafts_dir()) {
            write_atomic(&path, &self.segments[id].to_text())?;
        } else {
            self.upgrade_layout()?;
            write_atomic(&path, &crate::lock::file_text(&self.segments[id]))?;
            crate::lock::Lock::update(&self.root, id, crate::lock::Entry::of(self, id)?)?;
        }
        self.note_writer()?;
        self.paths.insert(id.to_string(), path);
        Ok(())
    }

    /// Brings a format 1 project to this dj's: the hashes in its segment files' headers move
    /// to segments.lock, and config.toml says `format = 2`. It goes by what is saved, not
    /// by what is in memory, so unsaved edits here change nothing in it. Returns whether
    /// there was anything to do.
    ///
    /// The order makes any stop safe: with the lock written and the format still 1, the
    /// headers are what counts and they are all there; once the format is 2 the lock is
    /// whole, and a header not yet rewritten is ignored.
    pub fn upgrade_layout(&mut self) -> Result<bool> {
        if self.keeps_lock() {
            return Ok(false);
        }
        let saved = Project::open(&self.root)?;
        if saved.keeps_lock() {
            // Another dj brought it over since this one opened it.
            self.config.format = saved.config.format;
            return Ok(false);
        }
        let mut lock = crate::lock::Lock::default();
        for id in saved.segments.keys() {
            lock.entries.extend(crate::lock::Entry::of(&saved, id)?);
        }
        lock.save(&self.root)?;
        let mut file = crate::tomlfile::TomlFile::open(&self.root.join("config.toml"))?;
        file.set(&["format"], &toml::Value::Integer(PROJECT_FORMAT as i64))?;
        file.save()?;
        self.config.format = PROJECT_FORMAT;
        for (id, r) in &saved.segments {
            let Some(path) = saved.paths.get(id) else { continue };
            let text = crate::lock::file_text(r);
            if std::fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
                write_atomic(path, &text)?;
            }
        }
        crate::console::note("dj", &format!("this project is now in format {PROJECT_FORMAT}: the hashes of {} segment(s) moved from their files to {} (docs/segments.md)", lock.entries.len(), crate::lock::FILE));
        Ok(true)
    }

    /// Segment `id` as it is saved: its file in `segments/`, with what segments.lock holds
    /// for it. (A draft: its file.)
    pub fn read_saved(&self, id: &str) -> Result<Segment> {
        let path = self.paths.get(id).ok_or_else(|| anyhow!("{id} has no file yet"))?;
        let mut r = Segment::load(path)?;
        if self.keeps_lock() && !path.starts_with(self.drafts_dir()) {
            crate::lock::strip(&mut r);
            // Its line fits by what the file says it plays, below the parent the file names.
            let parent = r.parent().filter(|p| self.segments.contains_key(*p));
            let above = match parent {
                Some(p) => self.chain(p)?,
                None => vec![],
            };
            let digest = crate::lock::digest_of(&r, &crate::player::devices_after(self, &above)?)?;
            let parent_end = parent.and_then(|p| self.segments[p].get("end-hash"));
            let lock = crate::lock::Lock::load(&self.root)?;
            if let Some(recorded) = lock.fitting_for(id, &digest, parent_end).map(|e| e.recorded.clone()) {
                recorded.put(&mut r);
            }
        }
        Ok(r)
    }

    /// Whether segment `id` is in memory exactly what is saved for it: nothing to save.
    pub fn is_as_saved(&self, id: &str) -> bool {
        let (Some(r), Ok(saved)) = (self.segments.get(id), self.read_saved(id)) else { return false };
        crate::lock::same(r, &saved)
    }

    /// Every segment in `segments/` as it is saved now, with its file: what `open` would
    /// load, for noticing what other tools changed. Err when a file doesn't read (it may be
    /// half written).
    pub fn saved_segments(&self) -> Result<BTreeMap<String, (PathBuf, Segment)>> {
        let mut segments = BTreeMap::new();
        let mut paths = BTreeMap::new();
        if let Ok(rd) = std::fs::read_dir(self.root.join("segments")) {
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some(SEGMENT_EXT) {
                    continue;
                }
                let mut r = Segment::load(&path)?;
                let Ok(id) = r.id().map(String::from) else { continue };
                if self.keeps_lock() {
                    crate::lock::strip(&mut r);
                }
                paths.insert(id.clone(), path);
                segments.insert(id, r);
            }
        }
        if self.keeps_lock() {
            crate::lock::Lock::load(&self.root)?.apply(&self.config.ports, &mut segments)?;
        }
        Ok(segments.into_iter().map(|(id, r)| { let p = paths.remove(&id).unwrap(); (id, (p, r)) }).collect())
    }

    /// Records this dj in config.toml's `dj` (the newest dj that wrote the project) when it's
    /// newer than what's there: only that line changes, the rest stays as written.
    pub fn note_writer(&mut self) -> Result<()> {
        if self.config.dj.as_deref().is_some_and(|v| version_tuple(v) >= version_tuple(DJ_VERSION)) {
            return Ok(());
        }
        let path = self.root.join("config.toml");
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let line = format!("dj = \"{DJ_VERSION}\"");
        // The lines before the first table are the root's: its `dj` line if it has one
        // (another dj may have written it since this one read the file), else after `format`.
        let mut out: Vec<String> = text.lines().map(String::from).collect();
        let root = out.iter().position(|l| l.trim_start().starts_with('[')).unwrap_or(out.len());
        let key = |l: &String, k: &str| l.trim_start().strip_prefix(k).is_some_and(|rest| rest.trim_start().starts_with('='));
        if let Some(i) = out[..root].iter().position(|l| key(l, "dj")) {
            let there = out[i].split('=').nth(1).unwrap_or("").split('#').next().unwrap_or("").trim().trim_matches('"').to_string();
            if version_tuple(&there) >= version_tuple(DJ_VERSION) {
                self.config.dj = Some(there);
                return Ok(());
            }
            out[i] = line;
        } else {
            let at = out[..root].iter().position(|l| key(l, "format")).map_or(0, |i| i + 1);
            out.insert(at, line);
        }
        write_atomic(&path, &(out.join("\n") + "\n"))?;
        self.config.dj = Some(DJ_VERSION.to_string());
        Ok(())
    }

    /// Sets `[core] build` in config.toml: only that line changes, the rest stays as written.
    pub fn set_core_build(&mut self, build: &str) -> Result<()> {
        let mut file = crate::tomlfile::TomlFile::open(&self.root.join("config.toml"))?;
        file.set(&["core", "build"], &build.into())?;
        file.save()?;
        self.config.core.build = build.to_string();
        self.note_writer()
    }

    /// Deletes the file of a segment that is no longer in the project (after an undo of
    /// a split or of a new segment). Does nothing if the segment was never saved.
    pub fn delete_segment_file(&mut self, id: &str) -> Result<()> {
        if let Some(path) = self.paths.remove(id) {
            if path.exists() {
                std::fs::remove_file(&path)?;
            }
            if self.keeps_lock() && !path.starts_with(self.drafts_dir()) {
                crate::lock::Lock::update(&self.root, id, None)?;
            }
        }
        Ok(())
    }

    /// Where a blob named by its whole hash is, as older projects have them
    /// (`<hash>.srm` for the header field `sram`, `<hash>.state` for `snapshot`).
    fn hash_named(&self, blob: &str, field: &str) -> PathBuf {
        self.root.join("blobs").join(format!("{blob}.{}", blob_ext(field)))
    }

    /// Blobs used to be named `blake3-<64 hex>` with no extension. Renames the ones the
    /// segments name to the current form.
    fn upgrade_blob_names(&self) -> Result<()> {
        for r in self.segments.values() {
            for field in ["snapshot", "sram"] {
                let Some(blob) = r.get(field) else { continue };
                let path = self.hash_named(blob, field);
                if path.exists() {
                    continue;
                }
                let Ok(entries) = std::fs::read_dir(self.root.join("blobs")) else { continue };
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with("blake3-") && crate::format::normalize_hash(&name) == blob {
                        std::fs::rename(e.path(), &path).with_context(|| format!("renaming blob {name}"))?;
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether tools warn before making a snapshot blob (`SNAPSHOT_WARNING`): unless the
    /// project says its game may be shared (`[rom] shareable = true`).
    pub fn warns_about_snapshots(&self) -> bool {
        self.config.rom.shareable != Some(true)
    }

    /// The files in blobs/ of `field`'s kind, by name.
    fn blob_files(&self, field: &str) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(self.root.join("blobs")) else { return vec![] };
        let mut out: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some(blob_ext(field)) && p.is_file()).collect();
        out.sort();
        out
    }

    /// The file holding the blob with content hash `blob` (what a header says), and its
    /// bytes. Looks at the files whose names end with the hash's first digits (or are the
    /// hash), then at every other file of that kind, so one renamed by hand is still found.
    fn find_blob(&self, blob: &str, field: &str) -> Result<(PathBuf, Vec<u8>)> {
        let files = self.blob_files(field);
        let stem = |p: &PathBuf| p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (named, others): (Vec<&PathBuf>, Vec<&PathBuf>) = files.iter().partition(|p| {
            let s = stem(p);
            s == blob || blob_name_parts(&s).is_some_and(|(_, h)| blob.starts_with(h))
        });
        let mut wrong = None;
        for p in named {
            let data = std::fs::read(p).with_context(|| format!("reading {}", p.display()))?;
            let actual = blob_id(&data);
            if actual == blob {
                return Ok((p.clone(), data));
            }
            wrong = Some((stem(p), actual));
        }
        for p in others {
            if file_hash(p).as_deref() == Some(blob) {
                return Ok((p.clone(), std::fs::read(p)?));
            }
        }
        match wrong {
            Some((name, actual)) => bail!("blob {name} has the wrong content (it hashes to {actual}, the segment names {blob})"),
            None => bail!("no {} with hash {blob} in blobs/", if field == "sram" { "save file" } else { "snapshot" }),
        }
    }

    pub fn read_blob(&self, blob: &str, field: &str) -> Result<Vec<u8>> {
        Ok(self.find_blob(blob, field)?.1)
    }

    /// The file of the blob with content hash `blob`, if blobs/ has it.
    pub fn blob_path(&self, blob: &str, field: &str) -> Option<PathBuf> {
        self.find_blob(blob, field).ok().map(|(p, _)| p)
    }

    /// The name people gave that blob: its file's name without the hash digits and the
    /// extension. None when blobs/ doesn't have it or it is named by its hash alone.
    pub fn blob_name_of(&self, blob: &str, field: &str) -> Option<String> {
        let stem = self.blob_path(blob, field)?.file_stem()?.to_string_lossy().into_owned();
        match blob_name_parts(&stem) {
            Some((name, _)) => Some(name.to_string()),
            None => (stem != blob).then_some(stem),
        }
    }

    /// Copies `data` into blobs/ as `<name>-<first 8 hex of its hash>` and returns the
    /// content hash, which is what a segment's header says. Content blobs/ already has,
    /// under any name, is not copied again.
    pub fn write_blob(&self, data: &[u8], field: &str, name: &str) -> Result<String> {
        Ok(self.write_blob_new(data, field, name)?.0)
    }

    /// `write_blob`, also saying which file it made, if it made one.
    pub fn write_blob_new(&self, data: &[u8], field: &str, name: &str) -> Result<(String, Option<PathBuf>)> {
        check_blob_name(name)?;
        let id = blob_id(data);
        if self.find_blob(&id, field).is_ok() {
            return Ok((id, None));
        }
        let path = self.root.join("blobs").join(format!("{}.{}", blob_file_stem(name, &id), blob_ext(field)));
        if path.exists() {
            bail!("blobs/ already has another file called {}: choose another name", path.file_name().unwrap_or_default().to_string_lossy());
        }
        std::fs::create_dir_all(self.root.join("blobs"))?;
        std::fs::write(&path, data)?;
        Ok((id, Some(path)))
    }

    /// The snapshots and save files in blobs/, by kind and file name.
    pub fn blobs(&self) -> Vec<BlobFile> {
        let mut out = vec![];
        for field in ["snapshot", "sram"] {
            for path in self.blob_files(field) {
                let Some(hash) = file_hash(&path) else { continue };
                let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let users = self.segments.iter().filter(|(_, r)| r.get(field) == Some(hash.as_str())).map(|(id, _)| id.clone()).collect();
                out.push(BlobFile { size: std::fs::metadata(&path).map_or(0, |m| m.len()), stem, hash, field, users });
            }
        }
        out
    }

    /// Gives the blob with content hash `blob` the name `name`: renames its file, keeping
    /// the hash digits. No segment changes, since segments name the hash. Returns the new
    /// file name without its extension.
    pub fn rename_blob(&self, blob: &str, field: &str, name: &str) -> Result<String> {
        check_blob_name(name)?;
        let (from, data) = self.find_blob(blob, field)?;
        let stem = blob_file_stem(name, blob);
        let to = self.root.join("blobs").join(format!("{stem}.{}", blob_ext(field)));
        if to != from {
            if to.exists() && std::fs::read(&to)? != data {
                bail!("blobs/ already has another file called {}: choose another name", to.file_name().unwrap_or_default().to_string_lossy());
            }
            std::fs::rename(&from, &to).with_context(|| format!("renaming {}", from.display()))?;
        }
        Ok(stem)
    }
}

/// A file in blobs/: its name without the extension, the hash of its content (what a
/// segment's header says), which field it is for, and the segments that name it.
pub struct BlobFile {
    pub stem: String,
    pub hash: String,
    pub field: &'static str,
    pub size: u64,
    pub users: Vec<String>,
}

/// The content hash of a file in blobs/, remembered until the file changes.
fn file_hash(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let stamp = (meta.modified().ok(), meta.len());
    static SEEN: std::sync::Mutex<Option<HashMap<PathBuf, ((Option<std::time::SystemTime>, u64), String)>>> = std::sync::Mutex::new(None);
    if let Some((s, h)) = SEEN.lock().unwrap().get_or_insert_with(HashMap::new).get(path) {
        if *s == stamp {
            return Some(h.clone());
        }
    }
    let id = blob_id(&std::fs::read(path).ok()?);
    SEEN.lock().unwrap().get_or_insert_with(HashMap::new).insert(path.to_path_buf(), (stamp, id.clone()));
    Some(id)
}

/// How many hex digits of its content hash a blob's file name ends with.
pub const BLOB_HASH_LEN: usize = 8;

/// A blob's file name without the extension: the name people chose and the start of its
/// content hash `id`.
pub fn blob_file_stem(name: &str, id: &str) -> String {
    format!("{name}-{}", &id[..BLOB_HASH_LEN.min(id.len())])
}

/// `world-3-save-a1b2c3d4` as (`world-3-save`, `a1b2c3d4`). None for a file named some
/// other way (by its whole hash, as older projects have them, or by hand).
pub fn blob_name_parts(stem: &str) -> Option<(&str, &str)> {
    let (name, h) = stem.rsplit_once('-')?;
    (!name.is_empty() && h.len() == BLOB_HASH_LEN && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then_some((name, h))
}

/// A blob name made from any text (a segment's title, a file's name): letters, digits,
/// `_` and `.` stay, everything else becomes one `-`.
pub fn blob_name(text: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars() {
        if c.is_alphanumeric() || c == '_' || c == '.' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_matches(['-', '.']).chars().take(60).collect();
    let out = out.trim_end_matches(['-', '.']);
    if out.is_empty() { "blob".to_string() } else { out.to_string() }
}

pub fn check_blob_name(name: &str) -> Result<()> {
    if name.is_empty() || name != blob_name(name) {
        bail!("`{name}` can't be a blob's name: use letters, digits, `-`, `_` and `.`, at most 60, starting and ending with a letter or digit (for example `{}`)", blob_name(name));
    }
    Ok(())
}

pub fn blob_id(data: &[u8]) -> String {
    crate::format::hash_hex(&blake3::hash(data))
}

/// The extension of a segment file.
pub const SEGMENT_EXT: &str = "segment";

/// A blob's extension, from the header field that names it.
pub fn blob_ext(field: &str) -> &'static str {
    if field == "sram" { "srm" } else { "state" }
}

pub fn sha256_file(path: &Path) -> Result<String> {
    use sha2::Digest;
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(format!("{:x}", sha2::Sha256::digest(&data)))
}

/// Writes a segment (or draft) file whole: to a temporary file beside it, then renamed over
/// it, so another process (the GUI, `dj mcp`) never reads it half-written.
pub fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod layering_tests {
    use super::*;

    fn table(s: &str) -> toml::Table {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn merges_tables_and_named_arrays() {
        let mut base = table("name = \"g\"\n[core]\nname = \"mesen\"\nbuild = \"1\"\n[core.options]\na = \"1\"\nb = \"2\"\n[[compare]]\nname = \"x\"\ncore = \"x.so\"\n[[symbols]]\nfile = \"a\"\nformat = \"csv\"\n");
        let top = table("[core.options]\nb = \"3\"\n[[compare]]\nname = \"x\"\npath = \"/x.so\"\n[[compare]]\nname = \"y\"\n[[symbols]]\nfile = \"b\"\nformat = \"csv\"\n");
        merge_toml(&mut base, top);
        assert_eq!(base["core"]["name"].as_str(), Some("mesen"));
        assert_eq!(base["core"]["options"]["a"].as_str(), Some("1"));
        assert_eq!(base["core"]["options"]["b"].as_str(), Some("3"));
        let cmp = base["compare"].as_array().unwrap();
        assert_eq!(cmp.len(), 2);
        assert_eq!(cmp[0]["core"].as_str(), Some("x.so"));
        assert_eq!(cmp[0]["path"].as_str(), Some("/x.so"));
        // Arrays without names are replaced.
        let sym = base["symbols"].as_array().unwrap();
        assert_eq!(sym.len(), 1);
        assert_eq!(sym[0]["file"].as_str(), Some("b"));
    }

    fn project(config: &str, local: Option<&str>) -> (PathBuf, Project) {
        let dir = std::env::temp_dir().join(format!("dj-layer-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join(".local")).unwrap();
        std::fs::write(dir.join("config.toml"), config).unwrap();
        if let Some(l) = local {
            std::fs::write(dir.join(".local/local.toml"), l).unwrap();
        }
        let col = Project::open(&dir).unwrap();
        (dir, col)
    }

    const CONFIG: &str = "format = 1\nname = \"g\"\ndatabase = false\n[rom]\nsha256 = \"\"\npath = \"roms/g.nes\"\n[core]\nname = \"mesen\"\nbuild = \"1\"\npath = \"/cores/mesen.so\"\n[hash]\nregions = [\"RAM\"]\n";

    #[test]
    fn add_symbol_map_appends_an_entry() {
        let commented = format!("# keep me\n{CONFIG}");
        let (dir, mut col) = project(&commented, None);
        std::fs::write(dir.join("game.dbg"), "").unwrap();
        let e = col.add_symbol_map(&dir.join("game.dbg")).unwrap();
        assert_eq!((e.file.as_str(), e.format.as_str()), ("game.dbg", "ca65-dbg"));
        assert_eq!(col.config.symbols.len(), 1);
        let text = std::fs::read_to_string(dir.join("config.toml")).unwrap();
        assert!(text.starts_with("# keep me\n") && text.ends_with("[[symbols]]\nfile = \"game.dbg\"\nformat = \"ca65-dbg\"\n"), "{text}");
        assert_eq!(Project::open(&dir).unwrap().config.symbols.len(), 1);
        // Twice is refused, and so is a name that doesn't say the format.
        assert!(col.add_symbol_map(&dir.join("game.dbg")).is_err());
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        assert!(col.add_symbol_map(&dir.join("notes.txt")).unwrap_err().to_string().contains("can't tell the format"));
        // A file outside the project is named where it is, and nothing is copied.
        let name = format!("dj-outside-{}.mlb", uuid::Uuid::new_v4());
        let outside = dir.parent().unwrap().join(&name);
        std::fs::write(&outside, "").unwrap();
        let e = col.add_symbol_map(&outside).unwrap();
        assert_eq!((e.file.clone(), e.format.as_str()), (format!("../{name}"), "mesen-mlb"));
        assert!(!dir.join("symbols").exists() && dir.join(&e.file).is_file());
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_alone_holds_machine_settings() {
        let (dir, col) = project(CONFIG, None);
        let s = col.settings().unwrap();
        assert_eq!(s.rom, Some(dir.join("roms/g.nes")));
        // A path without a drive (Windows) is relative to the project folder's drive: `join`
        // gives what dj resolves it to on every system.
        assert_eq!(s.core, Some(dir.join("/cores/mesen.so")));
        assert_eq!(s.database, Some(false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn local_wins_and_save_keeps_its_other_keys() {
        let local = "rom = \"/mine/g.nes\"\nname = \"mine\"\n[core]\npath = \"/mine/core.so\"\n[core.options]\nx = \"y\"\n";
        let (dir, col) = project(CONFIG, Some(local));
        assert_eq!(col.config.name, "mine");
        assert_eq!(col.config.core.name, "mesen");
        assert_eq!(col.config.core.options.get("x").map(String::as_str), Some("y"));
        let s = col.settings().unwrap();
        assert_eq!(s.rom, Some(dir.join("/mine/g.nes")));
        assert_eq!(s.core, Some(dir.join("/mine/core.so")));
        // Writing a machine setting keeps the overrides in local.toml.
        let mut l = col.load_local().unwrap();
        assert_eq!(l.core, Some(PathBuf::from("/mine/core.so")));
        l.core = Some(PathBuf::from("/other.so"));
        l.database = Some(true);
        col.save_local(&l).unwrap();
        let again = Project::open(&dir).unwrap();
        assert_eq!(again.config.name, "mine");
        assert_eq!(again.config.core.options.get("x").map(String::as_str), Some("y"));
        let s = again.settings().unwrap();
        assert_eq!(s.core, Some(dir.join("/other.so")));
        assert_eq!(s.database, Some(true));
        // The older `rom = "path"` was read, and is written back as `path` in a `[rom]` table.
        assert_eq!(s.rom, Some(dir.join("/mine/g.nes")));
        let text = std::fs::read_to_string(dir.join(".local").join("local.toml")).unwrap();
        assert!(text.contains("[rom]\npath = \"/mine/g.nes\"") && !text.contains("\nrom = ") && !text.starts_with("rom = "), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    fn table(s: &str) -> toml::Table {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn newer_formats_are_refused_and_newer_writers_noted() {
        let e = format!("{:#}", check_versions(&table("format = 3\ndj = \"0.4.0\"\nname = \"g\"\n")).unwrap_err());
        assert!(e.contains("format 3") && e.contains("dj 0.4.0") && e.contains("update dj"), "{e}");
        assert!(check_versions(&table("name = \"g\"\n")).is_err());
        assert!(check_versions(&table("format = 1\nname = \"g\"\n")).unwrap().is_empty());
        assert!(check_versions(&table("format = 2\nname = \"g\"\n")).unwrap().is_empty());
        let w = check_versions(&table("format = 1\ndj = \"999.0.0\"\nname = \"g\"\nfrobnicate = 1\n")).unwrap();
        assert!(w[0].contains("dj 999.0.0") && w[1].contains("frobnicate"), "{w:?}");
        assert!(version_tuple("0.10.2") > version_tuple("0.9.9") && version_tuple("1.0.0-dev") == version_tuple("1.0.0"));
    }

    /// Every setting dj writes into local.toml is one it knows when it reads the file back:
    /// the GUI's own `[gui]` table isn't "from a newer dj, or a typo".
    #[test]
    fn the_settings_dj_writes_are_known() {
        let mut t = table("format = 1\nname = \"g\"\n");
        for k in PROJECT_KEYS.iter().chain(&LOCAL_KEYS) {
            t.entry(k.to_string()).or_insert(toml::Value::Table(toml::Table::new()));
        }
        let w = check_versions(&t).unwrap();
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn saving_records_the_writer_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("dj-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("segments")).unwrap();
        let config = "format = 1\nname = \"g\"   # a comment kept as written\n\n[rom]\nsha256 = \"\"\nfile = \"g.nes\"\n[core]\nname = \"mesen\"\nbuild = \"1\"\n[hash]\nregions = [\"RAM\"]\n";
        std::fs::write(dir.join("config.toml"), config).unwrap();
        std::fs::write(dir.join("segments/a.segment"), "dj-replay 1\nid: a\nparent: none\nframes: 1\n---\n").unwrap();
        let mut col = Project::open(&dir).unwrap();
        col.save_segment("a").unwrap();
        let text = std::fs::read_to_string(dir.join("config.toml")).unwrap();
        // A format 1 project is in this dj's format once dj has saved to it.
        assert_eq!(text, config.replacen("format = 1\n", &format!("format = {PROJECT_FORMAT}\ndj = \"{DJ_VERSION}\"\n"), 1));
        assert!(std::fs::read_to_string(dir.join("segments/a.segment")).unwrap().starts_with("dj-segment 1\n"));
        // A newer dj's version isn't written over.
        std::fs::write(dir.join("config.toml"), config.replacen("format = 1\n", "format = 2\ndj = \"999.0.0\"\n", 1)).unwrap();
        let mut col = Project::open(&dir).unwrap();
        assert!(col.warnings.iter().any(|w| w.contains("999.0.0")));
        col.save_segment("a").unwrap();
        assert!(std::fs::read_to_string(dir.join("config.toml")).unwrap().contains("dj = \"999.0.0\""));
        // An older dj's is replaced where it stands, and so is one another dj wrote after
        // this one read the file: never a second `dj` line, which no dj could read.
        let older = config.replacen("format = 1\n", "format = 2\ndj = \"0.0.1\"\n", 1);
        std::fs::write(dir.join("config.toml"), &older).unwrap();
        let mut col = Project::open(&dir).unwrap();
        let mut beside = Project::open(&dir).unwrap();
        col.save_segment("a").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("config.toml")).unwrap(), older.replace("0.0.1", DJ_VERSION));
        beside.save_segment("a").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("config.toml")).unwrap(), older.replace("0.0.1", DJ_VERSION));
        Project::open(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// coverage.toml is what turns coverage on; a project from before it keeps its
    /// coverage, and gets the file from its annotations.toml.
    #[test]
    fn coverage_is_on_with_coverage_toml() {
        use crate::annotations::{Annotations, Kind};
        let dir = std::env::temp_dir().join(format!("dj-coverage-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("segments")).unwrap();
        std::fs::write(dir.join("config.toml"), "format = 1\nname = \"g\"\n[rom]\nsha256 = \"\"\nfile = \"g.nes\"\n[core]\nname = \"mesen\"\nbuild = \"1\"\n[hash]\nregions = [\"RAM\"]\n").unwrap();
        // Nothing says so: no coverage.
        let mut col = Project::open(&dir).unwrap();
        assert!(!col.coverage_on() && col.need_coverage().is_err() && col.warnings.is_empty());

        // From before coverage.toml: on, with a warning, and its annotations read.
        std::fs::write(dir.join("annotations.toml"), "# why\n[[data]]\nrange = \"0x10-0x1F\"\n").unwrap();
        let mut old = Project::open(&dir).unwrap();
        assert!(old.coverage.as_ref().is_some_and(|c| c.legacy) && old.warnings.iter().any(|w| w.contains("dj upgrade")), "{:?}", old.warnings);
        assert!(old.remove_coverage_file().is_err(), "not while annotations.toml turns it on");
        assert!(old.write_coverage_file().unwrap() && !old.write_coverage_file().unwrap());
        assert!(!dir.join("annotations.toml").exists() && old.warnings.is_empty());
        let text = std::fs::read_to_string(dir.join("coverage.toml")).unwrap();
        assert!(text.starts_with(crate::annotations::HEADER) && text.ends_with("# why\n[[data]]\nrange = \"0x10-0x1F\"\n"), "{text}");
        assert_eq!(Annotations::load(&dir).unwrap().ranges(Kind::Data, "PRG"), vec![(0x10, 0x1F)]);
        assert!(old.remove_coverage_file().is_err(), "nor one with annotations in it");

        // Its settings, and the files it includes.
        std::fs::write(dir.join("coverage.toml"), "regions = [\"prg\"]\ninclude = [\"more.toml\"]\n[[data]]\nrange = \"0x10\"\n").unwrap();
        std::fs::write(dir.join("more.toml"), "[[data]]\nrange = \"0x20\"\n").unwrap();
        let col2 = Project::open(&dir).unwrap();
        assert_eq!(col2.coverage_regions(), ["PRG".to_string()]);
        assert_eq!(Annotations::load(&dir).unwrap().ranges(Kind::Data, "PRG"), vec![(0x10, 0x10), (0x20, 0x20)]);
        std::fs::write(dir.join("more.toml"), "regions = [\"PRG\"]\n").unwrap();
        assert!(Annotations::load(&dir).is_err(), "settings go in coverage.toml itself");

        // On and off for a project with nothing in the file.
        std::fs::remove_file(dir.join("coverage.toml")).unwrap();
        assert!(col.write_coverage_file().unwrap() && col.coverage_on());
        assert_eq!(std::fs::read_to_string(dir.join("coverage.toml")).unwrap(), crate::annotations::HEADER);
        col.remove_coverage_file().unwrap();
        assert!(!col.coverage_on() && !dir.join("coverage.toml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_snapshot_warning_settings() {
        // A project says its game may be shared; nothing else turns the warning off.
        let config = |rom: &str| -> Config { toml::from_str(&format!("format = 1\nname = \"t\"\n[rom]\nsha256 = \"\"\n{rom}[core]\nname = \"c\"\nbuild = \"c\"\n[hash]\nregions = [\"RAM\"]\n")).unwrap() };
        assert_eq!(config("").rom.shareable, None);
        assert_eq!(config("shareable = true\n").rom.shareable, Some(true));
        assert!(!toml::to_string(&config("")).unwrap().contains("shareable"), "not written unless set");
        // "Don't show this again" is [gui] in local.toml.
        let l: LocalConfig = toml::from_str("[gui]\nhide_snapshot_warning = true\n").unwrap();
        let g = l.gui.unwrap();
        assert_eq!(g.hide_snapshot_warning, Some(true));
        assert!(g.tracks_coverage() && g.stores_snapshots());
        // The older key turns both off, unless the newer ones say.
        let l: LocalConfig = toml::from_str("[gui]\nlight_playback = true\nstore_snapshots = true\n").unwrap();
        let g = l.gui.unwrap();
        assert!(!g.tracks_coverage() && g.stores_snapshots());
        assert!(LOCAL_KEYS.contains(&"gui"));
    }


    #[test]
    fn blob_names() {
        assert_eq!(blob_name("World 3: the save!"), "World-3-the-save");
        assert_eq!(blob_name("../../etc/passwd"), "etc-passwd");
        assert_eq!(blob_name("  "), "blob");
        assert_eq!(blob_name(&"x".repeat(80)).len(), 60);
        assert!(check_blob_name("world-3_save.v2").is_ok());
        for bad in ["", "a b", "a/b", "-a", "a-", ".a"] {
            assert!(check_blob_name(bad).is_err(), "{bad}");
        }
        let id = blob_id(b"data");
        let stem = blob_file_stem("world-3", &id);
        assert_eq!(blob_name_parts(&stem), Some(("world-3", &id[..8])));
        // A whole hash, as older projects name blobs, is not a name.
        assert_eq!(blob_name_parts(&id), None);
        assert_eq!(blob_name_parts("world-3"), None);
    }
}
