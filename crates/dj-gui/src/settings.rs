//! Project > Project settings…: config.toml and .local/local.toml in one table. Each setting
//! has a cell for the project's value and one for this machine's, which says "inherit"
//! until it is given a value of its own (docs/config.md#layering). A changed cell is marked
//! until Save, and a setting or a section can carry a comment: the `#` lines above it in
//! the file. Saving changes the files a key at a time (`dj_core::tomlfile`), so what was
//! typed into them by hand stays.

use crate::keys::{self, key_cell, Slot};
use crate::record;
use crate::strings as t;
use crate::App;
use dj_core::controls::{control_from_name, control_name};
use dj_core::format::{direction, direction_of, InputKey, DEVICE_ANALOG, DEVICE_JOYPAD, JOYPAD};
use dj_core::tomlfile::TomlFile;
use eframe::egui::{self, RichText};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    /// A whole number, or one with a fraction.
    Number,
    Bool,
    Choice(&'static [&'static str]),
    /// A list of names, shown as chips.
    List,
    /// A table of names to text (a port's `labels`), shown as `NAME=text` chips.
    Map,
}

struct Def {
    section: usize,
    path: &'static [&'static str],
    kind: Kind,
    /// Changing it changes what the segments' hashes mean: they turn dirty.
    locked: bool,
    tip: &'static str,
}

/// The sections, and the table in config.toml each one's comment sits on (none: its settings
/// come from more than one table or from the top of the file, or are this machine's own).
const SECTIONS: [(&str, Option<&[&str]>); 14] = [
    (t::SET_PROJECT, None),
    (t::SET_ROM_SECTION, Some(&["rom"])),
    (t::SET_CORE_SECTION, Some(&["core"])),
    (t::SET_HASHING, Some(&["hash"])),
    (t::SET_SNAPSHOTS, Some(&["cache"])),
    (t::SET_THIS_MACHINE, None),
    (t::SET_RECORDING, None),
    (t::SET_AGENTS, None),
    (t::SET_CONTROLLERS, Some(&["ports"])),
    (t::SET_SYMBOL_MAPS, Some(&["symbols"])),
    (t::SET_CORE_OPTIONS, Some(&["core", "options"])),
    (t::SET_COMPARE, Some(&["compare"])),
    (t::SET_DECODERS, Some(&["decoders"])),
    (t::SET_SHORTCUTS, None),
];

/// The section of `[[compare]]`: an entry per comparison core, by name.
const COMPARE: usize = 11;

/// The section of `[[ports]]` and the keys that play their inputs.
const CONTROLLERS: usize = 8;

/// The GUI's shortcuts (`[keyboard.shortcuts]` in local.toml): this machine's, whatever the
/// project.
const SHORTCUTS: usize = 13;

/// The section of `[core.options]`: its rows are the options the core has and the files set.
const OPTIONS: usize = 10;

/// What a core says of its options: each one's default, and the values it takes.
type CoreOptions = std::collections::BTreeMap<String, (String, Vec<String>)>;

/// The sections whose settings are this machine's own (what the app remembers, how you
/// record, what an agent may do): they have no Project cell, unless config.toml sets one.
const LOCAL_ONLY: [usize; 3] = [5, 6, 7];

/// The order the sections are listed in.
const ORDER: [usize; 14] = [0, 1, 2, OPTIONS, 8, 3, 9, COMPARE, 12, 4, 5, 6, 7, SHORTCUTS];

/// The entries of the list of sections. Project also shows the ROM's and the core's
/// settings, each under its own heading (and with its own comment); Local, the last, shows
/// the three sections that are this machine's own; Shortcuts are this machine's too.
const LISTED: [usize; 10] = [0, OPTIONS, 8, 3, 9, COMPARE, 12, 4, LOCAL_ONLY[0], SHORTCUTS];

/// A listed section's name in the list.
fn listed_name(section: usize) -> &'static str {
    if section == LOCAL_ONLY[0] { t::SET_LOCAL_PAGE } else { SECTIONS[section].0 }
}

/// The sections a listed one shows.
fn shown_with(section: usize) -> &'static [usize] {
    const EACH: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
    match section {
        0 => &[0, 1, 2],
        5 => &LOCAL_ONLY,
        n => std::slice::from_ref(&EACH[n]),
    }
}

/// A column of a list's table: one key of its entries.
struct Col {
    key: &'static str,
    kind: Kind,
    width: f32,
    /// Shown in the rows that open under an entry, not in the table: a key few entries set.
    more: bool,
    /// Every entry has it.
    required: bool,
    tip: &'static str,
}

const fn col(key: &'static str, kind: Kind, width: f32, more: bool, required: bool, tip: &'static str) -> Col {
    Col { key, kind, width, more, required, tip }
}

/// A setting that is a list of tables (`[[ports]]`): a section of its own, a row per entry.
/// local.toml's list replaces config.toml's whole (docs/config.md#layering), so this
/// machine either inherits the project's list or has one of its own.
struct ListDef {
    section: usize,
    path: &'static [&'static str],
    cols: &'static [Col],
}

static LISTS: &[ListDef] = &[
    ListDef {
        section: 8,
        path: &["ports"],
        cols: &[
            col("port", Kind::Number, 60.0, false, true, t::SET_TIP_PORT),
            col("device", Kind::Choice(&["JOYPAD", "ANALOG", "MOUSE", "LIGHTGUN", "POINTER", "KEYBOARD", "NONE"]), 130.0, false, true, t::SET_TIP_DEVICE),
            col("hide", Kind::List, 330.0, true, false, t::SET_TIP_HIDE),
            col("labels", Kind::Map, 330.0, true, false, t::SET_TIP_LABELS),
            col("hidden", Kind::Bool, 100.0, true, false, t::SET_TIP_PORT_HIDDEN),
        ],
    },
    ListDef {
        section: 9,
        path: &["symbols"],
        cols: &[
            col("file", Kind::Text, 280.0, false, true, t::SET_TIP_SYMBOLS_FILE),
            col("format", Kind::Choice(&["ca65-dbg", "mesen-mlb", "splat", "ld-map", "elf", "csv"]), 110.0, false, true, t::SET_TIP_SYMBOLS_FORMAT),
            col("rom_header", Kind::Number, 160.0, true, false, t::SET_TIP_SYMBOLS_ROM_HEADER),
            col("region", Kind::Text, 160.0, true, false, t::SET_TIP_SYMBOLS_REGION),
            col("cpu_base", Kind::Number, 160.0, true, false, t::SET_TIP_SYMBOLS_CPU_BASE),
        ],
    },
    ListDef {
        section: 12,
        path: &["decoders"],
        cols: &[
            col("path", Kind::Text, 300.0, false, true, t::SET_TIP_DECODER_PATH),
            col("sha256", Kind::Text, 330.0, true, false, t::SET_TIP_DECODER_SHA),
            col("name", Kind::Text, 200.0, true, false, t::SET_TIP_DECODER_NAME),
        ],
    },
];

/// The keys of a `[[compare]]` entry the window has cells for, after its `name`.
const COMPARE_KEYS: [(&str, Kind, &str); 7] = [
    ("path", Kind::Text, t::SET_TIP_COMPARE_PATH),
    // `true`, `false` or a file: typed, and written as a boolean when it is one.
    ("content", Kind::Text, t::SET_TIP_COMPARE_CONTENT),
    ("sync", Kind::Choice(&["events", "state"]), t::SET_TIP_COMPARE_SYNC),
    ("preroll", Kind::Number, t::SET_TIP_COMPARE_PREROLL),
    ("options", Kind::Map, t::SET_TIP_COMPARE_OPTIONS),
    ("build", Kind::Text, t::SET_TIP_COMPARE_BUILD),
    ("sha256", Kind::Text, t::SET_TIP_COMPARE_SHA),
];

/// `content` as its cell has it: a boolean is the word.
fn content_shown(v: toml::Value) -> toml::Value {
    match v {
        toml::Value::Boolean(b) => b.to_string().into(),
        other => other,
    }
}

/// `content` as the file has it: `true` and `false` are booleans, anything else a path.
fn content_written(v: toml::Value) -> toml::Value {
    match v.as_str() {
        Some("true") => true.into(),
        Some("false") => false.into(),
        _ => v,
    }
}

/// One comparison core. `[[compare]]` entries merge by `name` across the two files
/// (docs/config.md#layering), so an entry is one row here with a cell per key in each file:
/// the shared entry carries what everyone needs, and each machine adds its own `path`.
#[derive(Clone, Debug)]
struct CompareEntry {
    name: String,
    /// A cell per `COMPARE_KEYS`, for config.toml and for local.toml.
    cells: Vec<[Cell; 2]>,
    /// Each file's keys the window has no cell for, kept as they are.
    extra: [toml::Table; 2],
    /// Whether each file has an entry of this name.
    in_file: [bool; 2],
    /// Whether the entry is in config.toml. One that isn't is this machine's alone: a core
    /// only this machine compares with.
    shared: bool,
}

impl CompareEntry {
    fn new(name: String, shared: bool) -> CompareEntry {
        CompareEntry { name, cells: COMPARE_KEYS.iter().map(|_| [Cell::default(), Cell::default()]).collect(), extra: [toml::Table::new(), toml::Table::new()], in_file: [false, false], shared }
    }
}

struct CompareState {
    orig: [Option<toml::Value>; 2],
    entries: Vec<CompareEntry>,
}

impl CompareState {
    fn load(config: &TomlFile, local: &TomlFile) -> CompareState {
        let orig = [config, local].map(|f| f.get(&["compare"]).filter(|v| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|x| x.is_table()))));
        let mut entries: Vec<CompareEntry> = vec![];
        for (side, list) in orig.iter().enumerate() {
            for table in list.iter().filter_map(|v| v.as_array()).flatten().filter_map(|t| t.as_table()) {
                let mut table = table.clone();
                let name = table.remove("name").and_then(|n| n.as_str().map(String::from)).unwrap_or_default();
                if !entries.iter().any(|e| e.name == name) {
                    entries.push(CompareEntry::new(name.clone(), false));
                }
                let entry = entries.iter_mut().find(|e| e.name == name).expect("just added");
                for ((key, kind, _), cells) in COMPARE_KEYS.iter().zip(&mut entry.cells) {
                    cells[side] = Cell::load(*kind, table.remove(*key).map(|v| if *key == "content" { content_shown(v) } else { v }), None);
                }
                entry.extra[side] = table;
                entry.in_file[side] = true;
                entry.shared |= side == 0;
            }
        }
        CompareState { orig, entries }
    }

    /// `[[compare]]` as the form has it for a file, or why an entry isn't complete. The
    /// project's list has the entries that are shared; this machine's has those that aren't,
    /// and the shared ones with something of this machine's own.
    fn now(&self, side: Side) -> Result<Option<toml::Value>, String> {
        let mut out = vec![];
        for (i, e) in self.entries.iter().enumerate() {
            let name = e.name.trim();
            if name.is_empty() {
                return Err(format!("entry {} needs a name", i + 1));
            }
            if self.entries.iter().filter(|o| o.name.trim() == name).count() > 1 {
                return Err(format!("two entries are named `{name}`"));
            }
            // What the project's cells hold for an entry that isn't shared isn't written.
            if side == Side::Project && !e.shared {
                continue;
            }
            let mut table = toml::Table::new();
            table.insert("name".into(), name.into());
            let mut own = false;
            for ((key, kind, _), cells) in COMPARE_KEYS.iter().zip(&e.cells) {
                if let Some(v) = cells[side as usize].now(*kind).map_err(|err| format!("{name}: {key}: {err}"))? {
                    table.insert(key.to_string(), if *key == "content" { content_written(v) } else { v });
                    own = true;
                }
            }
            own |= !e.extra[side as usize].is_empty();
            table.extend(e.extra[side as usize].clone());
            // A shared entry this machine has nothing of its own for isn't in its file
            // (unless the file had it so already).
            if side == Side::Project || !e.shared || own || e.in_file[1] {
                out.push(toml::Value::Table(table));
            }
        }
        Ok((!out.is_empty()).then_some(toml::Value::Array(out)))
    }

    fn changed(&self, side: Side) -> bool {
        self.now(side).map_or(true, |now| now != self.orig[side as usize])
    }
}

const fn def(section: usize, path: &'static [&'static str], kind: Kind, locked: bool, tip: &'static str) -> Def {
    Def { section, path, kind, locked, tip }
}

static DEFS: &[Def] = &[
    def(0, &["name"], Kind::Text, false, t::SET_TIP_NAME),
    def(1, &["rom", "file"], Kind::Text, false, t::SET_TIP_ROM_FILE),
    def(1, &["rom", "sha256"], Kind::Text, true, t::SET_TIP_ROM_SHA),
    def(1, &["rom", "shareable"], Kind::Bool, false, t::SET_TIP_ROM_SHAREABLE),
    def(1, &["rom", "path"], Kind::Text, false, t::SET_TIP_ROM_PATH),
    def(2, &["core", "name"], Kind::Text, false, t::SET_TIP_CORE_NAME),
    def(2, &["core", "build"], Kind::Text, true, t::SET_TIP_CORE_BUILD),
    def(2, &["core", "path"], Kind::Text, false, t::SET_TIP_CORE_PATH),
    def(3, &["hash", "regions"], Kind::List, true, t::SET_TIP_HASH_REGIONS),
    def(3, &["hash", "exclude"], Kind::List, true, t::SET_TIP_HASH_EXCLUDE),
    def(3, &["tick", "exec"], Kind::Text, true, t::SET_TIP_TICK_EXEC),
    def(4, &["cache", "preset"], Kind::Choice(&["small", "small-dense", "large", "large-dense"]), false, t::SET_TIP_CACHE_PRESET),
    def(4, &["cache", "page_kb"], Kind::Number, false, t::SET_TIP_CACHE_PAGE_KB),
    def(4, &["cache", "diff_every"], Kind::Number, false, t::SET_TIP_CACHE_DIFF_EVERY),
    def(4, &["cache", "diff_at_markers"], Kind::Bool, false, t::SET_TIP_CACHE_DIFF_AT_MARKERS),
    def(4, &["cache", "previews"], Kind::Choice(&["thumb", "full", "off"]), false, t::SET_TIP_CACHE_PREVIEWS),
    def(4, &["cache", "preview_at"], Kind::List, false, t::SET_TIP_CACHE_PREVIEW_AT),
    def(4, &["cache", "budget_gb"], Kind::Number, false, t::SET_TIP_CACHE_BUDGET),
    def(4, &["cache", "exclude"], Kind::List, false, t::SET_TIP_CACHE_EXCLUDE),
    def(5, &["database"], Kind::Bool, false, t::SET_TIP_DATABASE),
    def(5, &["max_memory_mb"], Kind::Number, false, t::SET_TIP_MAX_MEMORY),
    def(5, &["gui", "hide_snapshot_warning"], Kind::Bool, false, t::SET_TIP_HIDE_SNAPSHOT_WARNING),
    def(5, &["gui", "track_coverage"], Kind::Bool, false, t::SET_TIP_TRACK_COVERAGE),
    def(5, &["gui", "store_snapshots"], Kind::Bool, false, t::SET_TIP_STORE_SNAPSHOTS),
    def(6, &["record", "rewind_clears"], Kind::Bool, false, t::SET_TIP_RECORD_REWIND_CLEARS),
    def(6, &["record", "overwrite"], Kind::Bool, false, t::SET_TIP_RECORD_OVERWRITE),
    def(6, &["record", "extend"], Kind::Bool, false, t::SET_TIP_RECORD_EXTEND),
    def(6, &["record", "port"], Kind::Number, false, t::SET_TIP_RECORD_PORT),
    def(7, &["mcp", "allow"], Kind::Choice(&["query", "draft", "save"]), false, t::SET_TIP_MCP_ALLOW),
    def(7, &["mcp", "gui"], Kind::Bool, false, t::SET_TIP_MCP_GUI),
];

/// Which file a cell is in: config.toml, or .local/local.toml.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Project,
    Local,
}

impl Side {
    fn file(self) -> &'static str {
        match self {
            Side::Project => "config.toml",
            Side::Local => ".local/local.toml",
        }
    }

    /// What an empty cell says.
    fn unset(self) -> &'static str {
        match self {
            Side::Project => t::SET_NOT_SET,
            Side::Local => t::SET_INHERIT,
        }
    }
}

/// One setting in one file: what the file has, and what the form has now.
#[derive(Clone, Default, Debug)]
struct Cell {
    orig: Option<toml::Value>,
    /// The file's value isn't of the setting's kind: shown, and left to the file.
    foreign: bool,
    /// Text and Number: what is typed. Empty is unset.
    text: String,
    /// Bool, Choice and List: the value.
    value: Option<toml::Value>,
    /// List: the name being typed to add.
    add: String,
    comment_orig: String,
    comment: String,
}

fn fits(kind: Kind, v: &toml::Value) -> bool {
    match kind {
        Kind::Text | Kind::Choice(_) => v.is_str(),
        Kind::Number => v.is_integer() || v.is_float(),
        Kind::Bool => v.is_bool(),
        Kind::List => v.as_array().is_some_and(|a| a.iter().all(|x| x.is_str())),
        Kind::Map => v.as_table().is_some_and(|t| t.values().all(|x| x.is_str())),
    }
}

/// What a setting is when no file sets it, as its cell would show it. None: there is no one
/// value to name (a path, a name, a list that starts empty).
fn default_of(path: &[&str]) -> Option<&'static str> {
    Some(match path {
        ["rom", "shareable"] => t::SET_OFF,
        ["cache", "preset"] => "small",
        ["cache", "page_kb"] | ["cache", "diff_every"] | ["cache", "previews"] => t::SET_FROM_PRESET,
        ["cache", "diff_at_markers"] => t::SET_ON,
        ["cache", "preview_at"] => "start, marker",
        ["cache", "budget_gb"] => t::SET_NONE,
        ["database"] => t::SET_ON,
        ["max_memory_mb"] => "512",
        ["gui", "hide_snapshot_warning"] => t::SET_OFF,
        ["gui", "track_coverage"] | ["gui", "store_snapshots"] => t::SET_ON,
        ["record", "rewind_clears"] | ["record", "extend"] => t::SET_OFF,
        ["record", "overwrite"] => t::SET_ON,
        ["record", "port"] => "0",
        ["mcp", "allow"] => "draft",
        ["mcp", "gui"] => t::SET_OFF,
        // A comparison core's keys.
        ["compare", "sync"] => "events",
        ["compare", "preroll"] => "0",
        ["compare", "content"] => "true",
        _ => return None,
    })
}

/// What an empty cell says, with the value that holds while it is empty: the default. This
/// machine's cell beside a project's says only that it inherits: what it inherits is in
/// that cell, one over. `project_too`: the setting has a project cell at all.
fn unset_label(side: Side, project_too: bool, default: Option<&str>) -> String {
    let with = |word: &str, value: Option<&str>| value.map_or_else(|| word.to_string(), |v| format!("{word} ({v})"));
    match (side, project_too) {
        (Side::Local, true) => t::SET_INHERIT.to_string(),
        (Side::Project, _) if default.is_none() => t::SET_NOT_SET.to_string(),
        _ => with(t::SET_DEFAULT, default),
    }
}

/// A whole number as it is typed: decimal, or hex with `0x`.
fn whole(typed: &str) -> Option<i64> {
    match typed.strip_prefix("0x").or_else(|| typed.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(&hex.replace('_', ""), 16).ok(),
        None => typed.parse().ok(),
    }
}

fn shown(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Array(a) => a.iter().map(shown).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

impl Cell {
    fn load(kind: Kind, orig: Option<toml::Value>, comment: Option<String>) -> Cell {
        let foreign = orig.as_ref().is_some_and(|v| !fits(kind, v));
        let text = match (&orig, kind) {
            (Some(v), Kind::Text | Kind::Number) if !foreign => shown(v),
            _ => String::new(),
        };
        let comment = comment.unwrap_or_default();
        let mut value = orig.clone().filter(|_| !foreign);
        if let (Kind::Map, Some(toml::Value::Table(t))) = (kind, &value) {
            // As chips: `NAME=text`.
            value = Some(toml::Value::Array(t.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()).into()).collect()));
        }
        Cell { value, orig, foreign, text, add: String::new(), comment_orig: comment.clone(), comment }
    }

    /// The value the form has, or why what is typed isn't one.
    fn now(&self, kind: Kind) -> Result<Option<toml::Value>, String> {
        if self.foreign {
            return Ok(self.orig.clone());
        }
        let typed = self.text.trim();
        Ok(match kind {
            Kind::Text => (!typed.is_empty()).then(|| toml::Value::String(typed.to_string())),
            Kind::Number if typed.is_empty() => None,
            Kind::Number => Some(match (whole(typed).ok_or(()), typed.parse::<f64>()) {
                (Ok(i), _) => toml::Value::Integer(i),
                (_, Ok(f)) if f.is_finite() => toml::Value::Float(f),
                _ => return Err(format!("`{typed}` isn't a number")),
            }),
            Kind::Bool | Kind::Choice(_) => self.value.clone(),
            Kind::List => self.value.clone().filter(|v| v.as_array().is_some_and(|a| !a.is_empty())),
            Kind::Map => {
                let mut table = toml::Table::new();
                for chip in self.value.as_ref().and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str()) {
                    let (name, text) = chip.split_once('=').ok_or_else(|| format!("`{chip}` needs the form NAME=text"))?;
                    table.insert(name.trim().to_string(), text.trim().into());
                }
                (!table.is_empty()).then_some(toml::Value::Table(table))
            }
        })
    }

    fn changed(&self, kind: Kind) -> bool {
        self.now(kind).map_or(true, |now| now != self.orig)
    }

    fn comment_changed(&self) -> bool {
        self.comment.trim() != self.comment_orig
    }

    fn revert(&mut self, kind: Kind) {
        *self = Cell::load(kind, self.orig.clone(), Some(self.comment_orig.clone()).filter(|c| !c.is_empty()));
    }
}

/// One entry of a list: a cell per column, and the keys the form has no column for, which
/// are kept as they are.
#[derive(Clone, Debug)]
struct Row {
    extra: toml::Table,
    cells: Vec<Cell>,
    open: bool,
}

impl Row {
    fn load(cols: &[Col], mut table: toml::Table) -> Row {
        let cells = cols.iter().map(|c| Cell::load(c.kind, table.remove(c.key), None)).collect();
        Row { extra: table, cells, open: false }
    }

    fn value(&self, cols: &[Col]) -> Result<toml::Table, String> {
        let mut table = self.extra.clone();
        for (c, cell) in cols.iter().zip(&self.cells) {
            match cell.now(c.kind).map_err(|e| format!("{}: {e}", c.key))? {
                Some(v) => {
                    table.insert(c.key.to_string(), v);
                }
                None if c.required => return Err(format!("`{}` is needed", c.key)),
                None => {}
            }
        }
        Ok(table)
    }
}

/// A list in both files. No rows at all (None) is a file that doesn't have the list: "not
/// set" in config.toml, "inherit" in local.toml.
struct ListState {
    orig: [Option<toml::Value>; 2],
    rows: [Option<Vec<Row>>; 2],
    /// The file whose list is shown.
    side: Side,
}

impl ListState {
    fn load(def: &ListDef, config: &TomlFile, local: &TomlFile) -> ListState {
        let orig = [config, local].map(|f| f.get(def.path).filter(|v| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|x| x.is_table()))));
        let rows = [0, 1].map(|i| ListState::rows_of(def, &orig[i]));
        ListState { orig, rows, side: Side::Project }
    }

    fn rows_of(def: &ListDef, value: &Option<toml::Value>) -> Option<Vec<Row>> {
        Some(value.as_ref()?.as_array()?.iter().filter_map(|t| t.as_table()).map(|t| Row::load(def.cols, t.clone())).collect())
    }

    /// The list the form has for a file, or why an entry isn't complete.
    fn now(&self, def: &ListDef, side: Side) -> Result<Option<toml::Value>, String> {
        let Some(rows) = self.rows[side as usize].as_ref().filter(|r| !r.is_empty()) else { return Ok(None) };
        let mut out = vec![];
        for (i, row) in rows.iter().enumerate() {
            out.push(toml::Value::Table(row.value(def.cols).map_err(|e| format!("entry {}: {e}", i + 1))?));
        }
        Ok(Some(toml::Value::Array(out)))
    }

    fn changed(&self, def: &ListDef, side: Side) -> bool {
        self.now(def, side).map_or(true, |now| now != self.orig[side as usize])
    }

    fn revert(&mut self, def: &ListDef, side: Side) {
        self.rows[side as usize] = ListState::rows_of(def, &self.orig[side as usize]);
    }

    /// A new entry: for a port, the next port number with a joypad; else an empty one.
    fn new_row(def: &ListDef, rows: &[Row]) -> Row {
        let mut table = toml::Table::new();
        if def.path == ["ports"] {
            let last = rows.iter().filter_map(|r| r.cells[0].now(Kind::Number).ok().flatten()?.as_integer()).max().unwrap_or(0);
            table.insert("port".into(), (last + 1).into());
            table.insert("device".into(), "JOYPAD".into());
        }
        let mut row = Row::load(def.cols, table);
        // New, so every cell of it is a change.
        for cell in &mut row.cells {
            cell.orig = None;
        }
        row
    }
}

/// One core option: its value in each file, and what the core says of it.
struct OptionRow {
    key: String,
    cells: [Cell; 2],
    /// The values the core takes for it (none: the core isn't loaded, or doesn't read it).
    values: Vec<String>,
    default: Option<String>,
}

impl OptionRow {
    /// A menu of the core's values when it gave some; else text.
    fn kind(&self) -> Kind {
        if self.values.is_empty() { Kind::Text } else { Kind::Choice(&[]) }
    }
}

pub(crate) struct Settings {
    /// A row per entry of `DEFS`: the project's cell and this machine's.
    cells: Vec<[Cell; 2]>,
    /// `[core.options]`, a row per option, by name.
    options: Vec<OptionRow>,
    /// Whether the core told its options (it is loaded).
    core_known: bool,
    /// What the loaded core calls its inputs (`Core::input_names`).
    core_inputs: Vec<(InputKey, String)>,
    /// `[keyboard]` in local.toml: the keys that play inputs while recording, as the form
    /// has them, with the one waiting for a key press. One set, for whichever port records.
    pub(crate) keys: keys::KeymapEditor,
    /// As the file has them.
    keys_orig: keys::Keymap,
    /// One per entry of `LISTS`.
    lists: Vec<ListState>,
    /// `[[compare]]`.
    compare: CompareState,
    /// The comparison core that is loaded (Compare > Comparison core), by its entry's name,
    /// and what it says of its options: that entry's options are menus.
    compare_core: Option<(String, CoreOptions)>,
    /// A section's comment in config.toml: as the file has it, as the form has it, and
    /// whether the file has the table to carry one.
    section_comments: Vec<(String, String, bool)>,
    section: usize,
    search: String,
    /// The comment being edited: a setting's (its row and side), or a section's.
    editing: Option<CommentOf>,
    failed: Option<String>,
    /// Something the window did that is worth saying (a symbol map it copied in).
    note: Option<String>,
    /// The project's folder, which a symbol map's path is from.
    root: std::path::PathBuf,
    /// The project tracks no coverage (no coverage.toml): the settings that are only for
    /// coverage are shown greyed out, with why.
    coverage_off: bool,
    /// Changes are about to be dropped, by Discard changes or by closing: a pop-up asks first.
    asking: Option<Ask>,
}

/// What the pop-up's yes does after it drops the changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// The window stays, with the files' values.
    Discard,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CommentOf {
    Cell(usize, Side),
    /// A core option's, by its row.
    Option(usize, Side),
    Section(usize),
}

/// What is waiting to be saved.
#[derive(Default, PartialEq, Eq, Debug)]
struct Pending {
    changes: usize,
    /// Of those, the ones that turn segments dirty.
    locked: usize,
    /// A cell whose text isn't a value yet.
    invalid: Option<String>,
}

impl Settings {
    fn load(root: &Path) -> anyhow::Result<Settings> {
        let config = TomlFile::open(&root.join("config.toml"))?;
        let local = TomlFile::open(&root.join(".local").join("local.toml"))?;
        let mut s = Settings::from_files(&config, &local);
        s.root = root.to_path_buf();
        // As `Project::open` decides it, without reading the segments.
        let has_maps = dj_core::project::layered_table(root).is_ok_and(|t| t.get("symbols").and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty()));
        s.coverage_off = !root.join(dj_core::annotations::FILE).exists() && !root.join(dj_core::annotations::OLD_FILE).exists() && !has_maps;
        Ok(s)
    }

    fn from_files(config: &TomlFile, local: &TomlFile) -> Settings {
        let cells = DEFS.iter().map(|d| [Cell::load(d.kind, config.get(d.path), config.comment(d.path)), Cell::load(d.kind, local.get(d.path), local.comment(d.path))]).collect();
        let section_comments = SECTIONS
            .iter()
            .map(|(_, table)| {
                let c = table.and_then(|p| config.comment(p)).unwrap_or_default();
                (c.clone(), c, table.is_some_and(|p| config.get(p).is_some()))
            })
            .collect();
        let lists = LISTS.iter().map(|l| ListState::load(l, config, local)).collect();
        // Every option either file sets. The values are text until the core's are known.
        let table = |f: &TomlFile| f.get(&["core", "options"]).and_then(|v| v.as_table().cloned()).unwrap_or_default();
        let keys: std::collections::BTreeSet<String> = table(config).keys().chain(table(local).keys()).cloned().collect();
        let options = keys
            .into_iter()
            .map(|key| {
                let path = ["core", "options", key.as_str()];
                let cells = [config, local].map(|f| Cell::load(Kind::Text, f.get(&path), f.comment(&path)));
                OptionRow { key, cells, values: vec![], default: None }
            })
            .collect();
        let keyboard = local.get(&["keyboard"]).and_then(|v| v.try_into::<dj_core::project::KeyboardLocal>().ok());
        let keys_orig = keys::Keymap::from_local(keyboard.as_ref());
        Settings { cells, options, core_known: false, core_inputs: vec![], keys: keys::KeymapEditor::new(&keys_orig), keys_orig, lists, compare: CompareState::load(config, local), compare_core: None, section_comments, section: 0, search: String::new(), editing: None, failed: None, note: None, root: std::path::PathBuf::new(), coverage_off: false, asking: None }
    }

    /// What the loaded core says of its options: the options the files don't set get rows
    /// too, and each row its values. To call once, on a form nothing has changed in.
    fn set_core_options(&mut self, core: &CoreOptions) {
        self.core_known = !core.is_empty();
        for (key, (default, values)) in core {
            if !self.options.iter().any(|o| &o.key == key) {
                self.options.push(OptionRow { key: key.clone(), cells: [Cell::default(), Cell::default()], values: vec![], default: None });
            }
            let row = self.options.iter_mut().find(|o| &o.key == key).expect("just added");
            row.values = values.clone();
            row.default = Some(default.clone());
            // A menu's value is kept apart from typed text.
            for cell in &mut row.cells {
                *cell = Cell::load(Kind::Choice(&[]), cell.orig.clone(), Some(cell.comment_orig.clone()).filter(|c| !c.is_empty()));
            }
        }
        self.options.sort_by(|a, b| a.key.cmp(&b.key));
    }

    fn pending_in(&self, section: Option<usize>) -> Pending {
        let mut p = Pending::default();
        if section.is_none_or(|s| s == OPTIONS) {
            for row in &self.options {
                for cell in &row.cells {
                    let value = cell.changed(row.kind());
                    if value || cell.comment_changed() {
                        p.changes += 1;
                    }
                    // Every option is part of the setup the hashes were recorded with.
                    if value {
                        p.locked += 1;
                    }
                }
            }
        }
        for (d, row) in DEFS.iter().zip(&self.cells).filter(|(d, _)| section.is_none_or(|s| d.section == s)) {
            for cell in row {
                let value = cell.changed(d.kind);
                if value || cell.comment_changed() {
                    p.changes += 1;
                }
                if value && d.locked {
                    p.locked += 1;
                }
                if let (Err(e), None) = (cell.now(d.kind), &p.invalid) {
                    p.invalid = Some(format!("{}: {e}", d.path.join(".")));
                }
            }
        }
        for (def, list) in LISTS.iter().zip(&self.lists).filter(|(l, _)| section.is_none_or(|s| l.section == s)) {
            for side in [Side::Project, Side::Local] {
                if list.changed(def, side) {
                    p.changes += 1;
                }
                if let (Err(e), None) = (list.now(def, side), &p.invalid) {
                    p.invalid = Some(format!("{}, {e}", def.path.join(".")));
                }
            }
        }
        if section.is_none_or(|s| s == CONTROLLERS) && !self.keys.draft.game_eq(&self.keys_orig) {
            p.changes += 1;
        }
        if section.is_none_or(|s| s == SHORTCUTS) && self.keys.draft.shortcuts != self.keys_orig.shortcuts {
            p.changes += 1;
        }
        if section.is_none_or(|s| s == COMPARE) {
            for side in [Side::Project, Side::Local] {
                if self.compare.changed(side) {
                    p.changes += 1;
                }
                if let (Err(e), None) = (self.compare.now(side), &p.invalid) {
                    p.invalid = Some(format!("compare, {e}"));
                }
            }
        }
        for (i, (orig, now, _)) in self.section_comments.iter().enumerate() {
            if section.is_none_or(|s| s == i) && now.trim() != orig {
                p.changes += 1;
            }
        }
        p
    }

    /// Makes the form's changes in the two files (not yet written).
    fn apply(&self, config: &mut TomlFile, local: &mut TomlFile) -> anyhow::Result<()> {
        for (d, row) in DEFS.iter().zip(&self.cells) {
            for (cell, file) in row.iter().zip([&mut *config, &mut *local]) {
                let now = cell.now(d.kind).map_err(|e| anyhow::anyhow!("{}: {e}", d.path.join(".")))?;
                if now != cell.orig {
                    match &now {
                        Some(v) => file.set(d.path, v)?,
                        None => {
                            file.remove(d.path);
                        }
                    }
                }
                // A setting that isn't in the file has nowhere to carry a comment.
                if cell.comment_changed() && now.is_some() {
                    file.set_comment(d.path, &cell.comment)?;
                }
            }
        }
        for row in &self.options {
            let path = ["core", "options", row.key.as_str()];
            for (cell, file) in row.cells.iter().zip([&mut *config, &mut *local]) {
                let now = cell.now(row.kind()).map_err(|e| anyhow::anyhow!("{}: {e}", row.key))?;
                if now != cell.orig {
                    match &now {
                        Some(v) => file.set(&path, v)?,
                        None => {
                            file.remove(&path);
                        }
                    }
                }
                if cell.comment_changed() && now.is_some() {
                    file.set_comment(&path, &cell.comment)?;
                }
            }
        }
        for (def, list) in LISTS.iter().zip(&self.lists) {
            for (side, file) in [Side::Project, Side::Local].into_iter().zip([&mut *config, &mut *local]) {
                let now = list.now(def, side).map_err(|e| anyhow::anyhow!("{}, {e}", def.path.join(".")))?;
                if now != list.orig[side as usize] {
                    match &now {
                        Some(v) => file.set(def.path, v)?,
                        None => {
                            file.remove(def.path);
                        }
                    }
                }
            }
        }
        for (side, file) in [Side::Project, Side::Local].into_iter().zip([&mut *config, &mut *local]) {
            let now = self.compare.now(side).map_err(|e| anyhow::anyhow!("compare, {e}"))?;
            if now != self.compare.orig[side as usize] {
                match &now {
                    Some(v) => file.set(&["compare"], v)?,
                    None => {
                        file.remove(&["compare"]);
                    }
                }
            }
        }
        if self.keys.draft != self.keys_orig {
            local.set(&["keyboard"], &toml::Value::try_from(self.keys.draft.to_local())?)?;
        }
        for ((_, table), (orig, now, _)) in SECTIONS.iter().zip(&self.section_comments) {
            if let Some(table) = table.filter(|p| now.trim() != orig && config.get(p).is_some()) {
                config.set_comment(table, now)?;
            }
        }
        Ok(())
    }

    /// Writes the changes: both files are checked as a project before either is written.
    fn save(&self, root: &Path) -> anyhow::Result<()> {
        let mut config = TomlFile::open(&root.join("config.toml"))?;
        let mut local = TomlFile::open(&root.join(".local").join("local.toml"))?;
        let before = (config.text(), local.text());
        self.apply(&mut config, &mut local)?;
        dj_core::project::check_settings(&config.text(), &local.text())?;
        if config.text() != before.0 {
            config.save()?;
        }
        if local.text() != before.1 {
            local.save()?;
        }
        Ok(())
    }
}

impl App {
    /// Project > Project settings…
    pub(crate) fn project_settings(&mut self) {
        let Some(root) = self.col.as_ref().map(|c| c.root.clone()) else { return };
        let core = self.session.as_ref().map(|s| s.core.option_choices()).unwrap_or_default();
        match Settings::load(&root) {
            Ok(mut s) => {
                s.set_core_options(&core);
                s.compare_core = self.compare_core_options();
                s.core_inputs = self.session.as_ref().map(|s| s.core.input_names()).unwrap_or_default();
                self.dlg.settings = Some(s);
            }
            Err(e) => self.error(format!("Could not read the project's settings: {e:#}")),
        }
    }

    /// The loaded comparison core's name and options, when it declared any.
    fn compare_core_options(&self) -> Option<(String, CoreOptions)> {
        self.cmp.core.as_ref().map(|c| (c.name.clone(), c.core.option_choices())).filter(|(_, o)| !o.is_empty())
    }

    /// The settings at Controllers, where the keys for recording are.
    pub(crate) fn controller_settings(&mut self) {
        self.project_settings();
        if let Some(s) = &mut self.dlg.settings {
            s.section = CONTROLLERS;
        }
    }

    pub(crate) fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg.settings.take() else { return };
        let Some(root) = self.col.as_ref().map(|c| c.root.clone()) else { return };
        // A key cell waiting for a press has the keyboard (App::shortcuts gives it the key).
        let pending = d.pending_in(None);
        if pending.changes == 0 {
            d.asking = None;
        }
        // Saving opens the project again, which would drop edits to segments not yet saved.
        let blocked = if self.unsaved_edits() > 0 {
            Some(t::SET_SAVE_SEGMENTS_FIRST)
        } else if self.job.is_some() || self.hydrating.is_some() {
            Some(t::SET_WAIT_FOR_THE_JOB)
        } else {
            None
        };

        let mut open = true;
        let (mut save, mut discard, mut close) = (false, false, false);
        // The window opens WIDTH wide and can be sized, within what the app's window has room
        // for. Its parts are panels, so each takes its share at any size: the buttons along
        // the bottom, the sections down the left, and the settings in what is left.
        let room = ctx.content_rect().shrink(12.0);
        let size = egui::vec2(WIDTH.min(room.width()), 520.0_f32.min(room.height()));
        let window = egui::Window::new(t::SET_TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_pos(room.center() - size / 2.0)
            .default_size(size)
            .min_size(egui::vec2(460.0_f32.min(room.width()), 220.0_f32.min(room.height())))
            .max_size(room.size())
            .constrain_to(room);
        let plain = egui::Frame::new().inner_margin(4.0);
        window.show(ctx, |ui| {
            // The pop-up that asks about dropping changes is in front: nothing here answers.
            if d.asking.is_some() {
                ui.disable();
            }
            egui::Panel::bottom("settings_buttons").frame(plain).show(ui, |ui| {
                if let Some(e) = &d.failed {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                if let Some(n) = &d.note {
                    ui.label(RichText::new(n).weak());
                }
                ui.horizontal(|ui| {
                    let reason = pending.invalid.as_deref().or(blocked).or((pending.changes == 0).then_some(t::SET_NOTHING_CHANGED));
                    let label = match pending.changes {
                        0 => t::SET_SAVE.to_string(),
                        1 => t::SET_SAVE_ONE.to_string(),
                        n => format!("Save {n} changes"),
                    };
                    save = ui.add_enabled(reason.is_none(), egui::Button::new(label)).on_disabled_hover_text(reason.unwrap_or_default()).clicked();
                    discard = ui.add_enabled(pending.changes > 0, egui::Button::new(t::SET_DISCARD)).on_hover_text(t::SET_DISCARD_TIP).on_disabled_hover_text(t::SET_NOTHING_CHANGED).clicked();
                    close = ui.button(t::SET_CLOSE).clicked();
                    if pending.locked > 0 {
                        ui.colored_label(ui.visuals().warn_fg_color, if pending.locked == 1 { t::SET_ONE_NEEDS_PLAY.to_string() } else { format!("{} changes mean every segment needs playing again", pending.locked) });
                    } else if let (Some(why), true) = (pending.invalid.as_deref().or(blocked), pending.changes > 0) {
                        ui.label(RichText::new(why).weak());
                    }
                });
            });
            egui::Panel::left("settings_sections").frame(plain).resizable(false).exact_size(SIDE).show(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut d.search).hint_text(t::SET_SEARCH).desired_width(f32::INFINITY));
                ui.add_space(4.0);
                egui::ScrollArea::vertical().id_salt("settings_sections_list").auto_shrink([false, false]).show(ui, |ui| {
                    for i in LISTED {
                        let name = listed_name(i);
                        // With the changes of every section it shows.
                        let p = shown_with(i).iter().map(|s| d.pending_in(Some(*s))).fold(Pending::default(), |mut all, p| {
                            all.changes += p.changes;
                            all.locked += p.locked;
                            all
                        });
                        ui.horizontal(|ui| {
                            if ui.selectable_label(d.section == i && d.search.trim().is_empty(), name).clicked() {
                                d.section = i;
                                d.search.clear();
                                d.editing = None;
                            }
                            if p.changes > 0 {
                                let colour = if p.locked > 0 { ui.visuals().warn_fg_color } else { ui.visuals().hyperlink_color };
                                dot(ui, Some(colour), egui::Sense::hover());
                                ui.label(RichText::new(p.changes.to_string()).small().color(colour));
                            }
                        });
                    }
                });
            });
            egui::CentralPanel::default().frame(plain).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("settings_table").auto_shrink([false, false]).show(ui, |ui| {
                    let query = d.search.trim().to_lowercase();
                    if query.is_empty() {
                        for (n, section) in shown_with(d.section).iter().enumerate() {
                            if n > 0 {
                                ui.add_space(10.0);
                            }
                            section_ui(ui, &mut d, *section);
                        }
                    } else {
                        let hits: Vec<usize> = ORDER.into_iter().filter(|s| DEFS.iter().any(|def| def.section == *s && matches(def, &query)) || LISTS.iter().any(|l| l.section == *s && list_matches(l, &query)) || (*s == OPTIONS && d.options.iter().any(|o| option_matches(o, &query))) || (*s == COMPARE && compare_matches(&d.compare, &query)) || (*s == SHORTCUTS && keys::any_shortcut_matches(&query))).collect();
                        if hits.is_empty() {
                            ui.label(RichText::new(t::SET_NOTHING_FOUND).weak());
                        }
                        for s in hits {
                            section_ui(ui, &mut d, s);
                            ui.add_space(6.0);
                        }
                    }
                    comment_editor(ui, &mut d);
                });
            });
        });

        if save {
            match d.save(&root) {
                Ok(()) => {
                    let section = d.section;
                    self.info(format!("Saved {} to the project's settings", if pending.changes == 1 { "1 change".to_string() } else { format!("{} changes", pending.changes) }));
                    self.reload();
                    // The form again, from what the files hold now.
                    self.project_settings();
                    if let Some(s) = &mut self.dlg.settings {
                        s.section = section;
                    }
                    return;
                }
                Err(e) => d.failed = Some(format!("Not saved: {e:#}")),
            }
        }
        if close || !open {
            if pending.changes == 0 {
                return;
            }
            d.asking = Some(Ask::Close);
        } else if discard {
            d.asking = Some(Ask::Discard);
        }

        // Before changes are dropped: yes drops them, Cancel goes back to the settings.
        if let Some(ask) = d.asking {
            let (mut yes, mut cancel) = (false, false);
            let mut asking = true;
            egui::Window::new(t::SET_ASK_TITLE).open(&mut asking).collapsible(false).resizable(false).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(RichText::new(if pending.changes == 1 { t::SET_ASK_ONE.to_string() } else { format!("{} changes aren't saved.", pending.changes) }).strong());
                ui.label(if ask == Ask::Close { t::SET_ASK_CLOSE } else { t::SET_ASK_DISCARD });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    yes = ui.button(t::SET_DISCARD).clicked();
                    cancel = ui.button(t::CANCEL).clicked();
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
            });
            if yes && ask == Ask::Close {
                return;
            }
            if yes {
                // The form again from the files, where it was.
                match Settings::load(&root) {
                    Ok(mut fresh) => {
                        fresh.set_core_options(&self.session.as_ref().map(|s| s.core.option_choices()).unwrap_or_default());
                        fresh.core_inputs = std::mem::take(&mut d.core_inputs);
                        fresh.compare_core = d.compare_core.take();
                        fresh.section = d.section;
                        fresh.search = std::mem::take(&mut d.search);
                        for (list, old) in fresh.lists.iter_mut().zip(&d.lists) {
                            list.side = old.side;
                        }
                        d = fresh;
                    }
                    Err(e) => {
                        d.failed = Some(format!("Could not read the settings again: {e:#}"));
                        d.asking = None;
                    }
                }
            } else if cancel || !asking {
                d.asking = None;
            }
        }
        self.dlg.settings = Some(d);
    }
}

fn matches(def: &Def, query: &str) -> bool {
    def.path.join(".").contains(query) || def.tip.to_lowercase().contains(query) || SECTIONS[def.section].0.to_lowercase().contains(query)
}

fn option_matches(row: &OptionRow, query: &str) -> bool {
    row.key.to_lowercase().contains(query) || SECTIONS[OPTIONS].0.to_lowercase().contains(query)
}

fn compare_matches(compare: &CompareState, query: &str) -> bool {
    SECTIONS[COMPARE].0.to_lowercase().contains(query) || "compare".contains(query) || COMPARE_KEYS.iter().any(|(k, _, tip)| k.contains(query) || tip.to_lowercase().contains(query)) || compare.entries.iter().any(|e| e.name.to_lowercase().contains(query))
}

fn list_matches(list: &ListDef, query: &str) -> bool {
    list.path.join(".").contains(query) || SECTIONS[list.section].0.to_lowercase().contains(query) || list.cols.iter().any(|c| c.key.contains(query) || c.tip.to_lowercase().contains(query))
}

/// The width the window opens at, in points. Each setting's name is on a line of its own
/// above its cells, so a long name costs no width.
const WIDTH: f32 = 900.0;
/// The list of sections.
const SIDE: f32 = 120.0;

/// A cell's width, with the room for its change mark: two cells and their comment marks fill
/// the width there is.
fn cell_width(ui: &egui::Ui) -> f32 {
    ((ui.available_width() - 2.0 * 18.0 - 4.0 * ui.spacing().item_spacing.x) / 2.0).clamp(150.0, 420.0)
}

/// The names of the two files, over their cells.
#[allow(non_snake_case)]
fn file_heads(ui: &mut egui::Ui, sides: &[Side], CELL: f32) {
    ui.horizontal(|ui| {
        for side in sides {
            ui.allocate_ui_with_layout(egui::vec2(CELL, 14.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(CELL);
                ui.add_space(18.0);
                ui.label(RichText::new(if *side == Side::Project { t::SET_COL_PROJECT } else { t::SET_COL_LOCAL }).weak().small());
            });
            // The room of a cell's comment mark.
            ui.add_space(18.0);
        }
    });
}

/// A section: its name and comment, then a row per setting.
fn section_ui(ui: &mut egui::Ui, d: &mut Settings, section: usize) {
    let query = d.search.trim().to_lowercase();
    ui.horizontal(|ui| {
        ui.label(RichText::new(SECTIONS[section].0).strong());
        let (orig, now, there) = &d.section_comments[section];
        if SECTIONS[section].1.is_some() {
            let mark = comment_mark(ui, now, now.trim() != orig, *there, t::SET_SECTION_COMMENT_TIP, t::SET_SECTION_NOT_IN_FILE);
            if mark.clicked() {
                d.editing = (d.editing != Some(CommentOf::Section(section))).then_some(CommentOf::Section(section));
            }
        }
    });
    if let Some(li) = LISTS.iter().position(|l| l.section == section) {
        list_ui(ui, d, li);
        return;
    }
    if section == OPTIONS {
        options_ui(ui, d, &query);
        return;
    }
    if section == COMPARE {
        compare_ui(ui, d);
        return;
    }
    if section == SHORTCUTS {
        keys::shortcuts_ui(ui, &mut d.keys, &query);
        return;
    }
    // A section of this machine's own settings shows config.toml's cell only where that
    // file sets one after all (it may: docs/config.md#layering).
    let rows = || DEFS.iter().enumerate().filter(|(_, def)| def.section == section);
    let project_too = !LOCAL_ONLY.contains(&section) || rows().any(|(i, _)| d.cells[i][0].orig.is_some());
    let sides: &[Side] = if project_too { &[Side::Project, Side::Local] } else { &[Side::Local] };
    #[allow(non_snake_case)]
    let CELL = cell_width(ui);
    file_heads(ui, sides, CELL);
    for (i, def) in rows().filter(|(_, def)| query.is_empty() || matches(def, &query)) {
        let tip = if def.locked { format!("{}\n\n{}", def.tip, t::SET_LOCKED_TIP) } else { def.tip.to_string() };
        // A setting only for coverage, in a project that tracks none: there to see, not to set.
        let no_coverage = d.coverage_off && def.path == ["gui", "track_coverage"];
        let tip = if no_coverage { format!("{tip}\n\n{}", t::NO_COVERAGE_IN_THIS_PROJECT) } else { tip };
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(def.path.join(".")).monospace()).on_hover_text(&tip);
            if no_coverage {
                ui.label(RichText::new(t::SET_NO_COVERAGE).small().weak()).on_hover_text(&tip);
            }
            if def.locked {
                ui.label(RichText::new(t::SET_PINNED).small().color(ui.visuals().warn_fg_color)).on_hover_text(&tip);
            }
        });
        ui.horizontal(|ui| {
            if no_coverage {
                ui.disable();
            }
            for &side in sides {
                let cell = &mut d.cells[i][side as usize];
                let unset = unset_label(side, project_too, default_of(def.path));
                cell_ui(ui, def.kind, def.locked, (0, i, 0), side, &unset, CELL, cell);
                let has_value = matches!(cell.now(def.kind), Ok(Some(_)));
                let mark = comment_mark(ui, &cell.comment, cell.comment_changed(), has_value, t::SET_COMMENT_TIP, t::SET_COMMENT_NEEDS_VALUE);
                if mark.clicked() {
                    let this = CommentOf::Cell(i, side);
                    d.editing = (d.editing != Some(this)).then_some(this);
                }
            }
        });
    }
}

/// A filled circle (or, with no colour, the room one takes): a change's mark, drawn so it
/// doesn't depend on a font having the character.
fn dot(ui: &mut egui::Ui, colour: Option<egui::Color32>, sense: egui::Sense) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), sense);
    if let Some(colour) = colour {
        ui.painter().circle_filled(rect.center(), if response.hovered() && sense.senses_click() { 5.0 } else { 4.0 }, colour);
    }
    response
}

/// The `#` that opens a comment: strong when there is one, and what it says on hover.
fn comment_mark(ui: &mut egui::Ui, comment: &str, changed: bool, enabled: bool, tip: &str, disabled_tip: &str) -> egui::Response {
    let has = !comment.trim().is_empty();
    let mut text = RichText::new("#").monospace();
    text = if changed {
        text.color(ui.visuals().hyperlink_color).strong()
    } else if has {
        text.strong()
    } else {
        text.weak()
    };
    let r = ui.add_enabled(enabled, egui::Button::new(text).frame(false)).on_disabled_hover_text(disabled_tip);
    if has { r.on_hover_text(comment.trim().to_string()) } else { r.on_hover_text(tip) }
}

/// One setting in one file: a mark when it is changed (click: put it back), and its value.
/// `id` tells the cell from every other; `unset` is what an empty one says.
#[allow(clippy::too_many_arguments)]
fn cell_ui(ui: &mut egui::Ui, kind: Kind, locked: bool, id: (usize, usize, usize), side: Side, unset: &str, cell_width: f32, cell: &mut Cell) {
    cell_ui_with(ui, kind, locked, id, side, unset, cell_width, cell, &[]);
}

/// `more`: values a menu offers besides its kind's own (a core option's, from the core).
#[allow(clippy::too_many_arguments)]
fn cell_ui_with(ui: &mut egui::Ui, kind: Kind, locked: bool, id: (usize, usize, usize), side: Side, unset: &str, cell_width: f32, cell: &mut Cell, more: &[String]) {
    ui.horizontal(|ui| {
        ui.set_width(cell_width);
        // The mark has its room whether it shows or not, so the value beside it doesn't
        // move (or lose the keyboard) when a first key makes the cell a changed one.
        if cell.changed(kind) {
            let colour = if locked { ui.visuals().warn_fg_color } else { ui.visuals().hyperlink_color };
            let was = cell.orig.as_ref().map_or_else(|| unset.to_string(), shown);
            if dot(ui, Some(colour), egui::Sense::click()).on_hover_text(format!("Changed. In {}: {was}\nClick to put it back.", side.file())).clicked() {
                cell.revert(kind);
            }
        } else {
            dot(ui, None, egui::Sense::hover());
        }
        if cell.foreign {
            ui.label(RichText::new(cell.orig.as_ref().map(shown).unwrap_or_default()).weak()).on_hover_text(t::SET_FOREIGN_TIP);
            return;
        }
        let hint = RichText::new(unset).weak();
        let width = ui.available_width() - 4.0;
        match kind {
            Kind::Text | Kind::Number => {
                let bad = cell.now(kind).is_err();
                let mut edit = egui::TextEdit::singleline(&mut cell.text).id_salt(("set_text", id, side as usize)).hint_text(hint).desired_width(width);
                if bad {
                    edit = edit.text_color(ui.visuals().error_fg_color);
                }
                ui.add(edit);
            }
            Kind::Bool => {
                let text = match cell.value.as_ref().and_then(|v| v.as_bool()) {
                    Some(true) => RichText::new(t::SET_ON),
                    Some(false) => RichText::new(t::SET_OFF),
                    None => hint,
                };
                egui::ComboBox::from_id_salt(("set", id, side as usize)).width(width - 8.0).selected_text(text).show_ui(ui, |ui| {
                    crate::widgets::no_gaps(ui);
                    ui.selectable_value(&mut cell.value, None, unset);
                    ui.selectable_value(&mut cell.value, Some(true.into()), t::SET_ON);
                    ui.selectable_value(&mut cell.value, Some(false.into()), t::SET_OFF);
                });
            }
            Kind::Choice(choices) => {
                let current = cell.value.as_ref().and_then(|v| v.as_str()).map(String::from);
                let text = current.clone().map_or(hint, RichText::new);
                egui::ComboBox::from_id_salt(("set", id, side as usize)).width(width - 8.0).selected_text(text).show_ui(ui, |ui| {
                    crate::widgets::no_gaps(ui);
                    ui.selectable_value(&mut cell.value, None, unset);
                    // A value the file has that isn't one dj knows is kept on offer.
                    let known: Vec<String> = choices.iter().map(|c| c.to_string()).chain(more.iter().cloned()).collect();
                    for c in known.iter().cloned().chain(current.filter(|c| !known.contains(c))) {
                        ui.selectable_value(&mut cell.value, Some(c.clone().into()), c);
                    }
                });
            }
            Kind::List | Kind::Map => {
                let mut items: Vec<String> = cell.value.as_ref().and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let before = items.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let mut gone = None;
                    for (n, item) in items.iter().enumerate() {
                        if ui.add(egui::Button::new(RichText::new(format!("{item}  x")).small())).on_hover_text(t::SET_LIST_REMOVE_TIP).clicked() {
                            gone = Some(n);
                        }
                    }
                    if let Some(n) = gone {
                        items.remove(n);
                    }
                    let add_hint = if items.is_empty() { hint } else { RichText::new(t::SET_LIST_ADD).weak() };
                    let r = ui.add(egui::TextEdit::singleline(&mut cell.add).id_salt(("set_add", id, side as usize)).hint_text(add_hint).desired_width(70.0)).on_hover_text(if kind == Kind::Map { t::SET_MAP_ADD_TIP } else { t::SET_LIST_ADD_TIP });
                    let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let typed = cell.add.trim().to_string();
                    if entered && !typed.is_empty() {
                        if !items.contains(&typed) {
                            items.push(typed);
                        }
                        cell.add.clear();
                        r.request_focus();
                    }
                });
                if items != before {
                    cell.value = (!items.is_empty()).then(|| toml::Value::Array(items.into_iter().map(toml::Value::String).collect()));
                }
            }
        }
        if locked && side == Side::Local && matches!(cell.now(kind), Ok(Some(_))) {
            ui.colored_label(ui.visuals().warn_fg_color, "!").on_hover_text(t::SET_LOCAL_LOCKED_TIP);
        }
    });
}

/// `[core.options]`: a row per option, the core's values as a menu when the core is loaded.
fn options_ui(ui: &mut egui::Ui, d: &mut Settings, query: &str) {
    let weak = ui.visuals().weak_text_color();
    ui.label(RichText::new(if d.core_known { t::SET_OPTIONS_NOTE } else { t::SET_OPTIONS_NO_CORE }).weak().small());
    // The section's own name as the search shows every option.
    let all = query.is_empty() || SECTIONS[OPTIONS].0.to_lowercase().contains(query);
    #[allow(non_snake_case)]
    let CELL = cell_width(ui);
    file_heads(ui, &[Side::Project, Side::Local], CELL);
    for (i, row) in d.options.iter_mut().enumerate().filter(|(_, o)| all || o.key.to_lowercase().contains(query)) {
        let kind = row.kind();
        // What plays: this machine's value, else the project's, else the core's default.
        let playing = row.cells.iter().rev().find_map(|c| c.now(kind).ok().flatten()).and_then(|v| v.as_str().map(String::from));
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let tip = match (&row.default, d.core_known) {
                (Some(default), _) => format!("The core's default: {default}\n\n{}", t::SET_LOCKED_TIP),
                (None, true) => t::SET_OPTION_UNREAD.to_string(),
                (None, false) => t::SET_LOCKED_TIP.to_string(),
            };
            let name = RichText::new(&row.key).monospace();
            ui.label(if row.default.is_none() && d.core_known { name.weak() } else { name }).on_hover_text(tip);
            if let (Some(default), Some(now)) = (&row.default, &playing) {
                if now != default {
                    dot(ui, Some(weak), egui::Sense::hover()).on_hover_text(format!("Not the core's default, which is {default}"));
                }
            }
        });
        ui.horizontal(|ui| {
            for side in [Side::Project, Side::Local] {
                let unset = option_unset_label(side, true, row.default.as_deref());
                let cell = &mut row.cells[side as usize];
                cell_ui_with(ui, kind, true, (100, i, 0), side, &unset, CELL, cell, &row.values);
                let has_value = matches!(cell.now(kind), Ok(Some(_)));
                let mark = comment_mark(ui, &cell.comment, cell.comment_changed(), has_value, t::SET_COMMENT_TIP, t::SET_COMMENT_NEEDS_VALUE);
                if mark.clicked() {
                    let this = CommentOf::Option(i, side);
                    d.editing = (d.editing != Some(this)).then_some(this);
                }
            }
        });
    }
}

/// A list's entries as rows of cells, with the keys few entries set in rows that open.
/// For symbol maps, each row has Browse: what choosing a file came to is returned, a note to
/// show (or none) or why the file couldn't be used.
fn rows_ui(ui: &mut egui::Ui, def: &ListDef, rows: &mut Vec<Row>, side: Side, li: usize, root: &Path) -> Option<Result<Option<String>, String>> {
    let mut browsed = None;
    ui.horizontal(|ui| {
        for c in def.cols.iter().filter(|c| !c.more) {
            ui.allocate_ui(egui::vec2(c.width, 14.0), |ui| {
                ui.set_width(c.width);
                ui.add_space(14.0);
                ui.label(RichText::new(c.key).monospace().weak().small()).on_hover_text(c.tip);
            });
        }
    });
    enum Act {
        Up(usize),
        Remove(usize),
    }
    let mut act = None;
    for (i, row) in rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            for (c, col) in def.cols.iter().enumerate().filter(|(_, col)| !col.more) {
                cell_ui(ui, col.kind, false, (1 + li, i, c), side, t::SET_NOT_SET, col.width, &mut row.cells[c]);
            }
            // A file to find: a symbol map, or a decoder's library.
            let symbols = def.path == ["symbols"];
            if (symbols || def.path == ["decoders"]) && ui.small_button(t::NEW_BROWSE).on_hover_text(t::SET_SYMBOLS_BROWSE_TIP).clicked() {
                if let Some(picked) = rfd::FileDialog::new().set_title(if symbols { t::CHOOSE_A_SYMBOL_MAP } else { t::SET_CHOOSE_A_DECODER }).set_directory(root).pick_file() {
                    browsed = Some(symbol_map_path(root, &picked).map(|(path, note)| {
                        row.cells[0].text = path;
                        // The format the file's name says, unless one is chosen already.
                        if let (true, None, Some(format)) = (symbols, &row.cells[1].value, dj_core::analysis::known_format(&picked)) {
                            row.cells[1].value = Some(format.into());
                        }
                        note
                    }));
                }
            }
            let set = def.cols.iter().zip(&row.cells).filter(|(col, cell)| col.more && !matches!(cell.now(col.kind), Ok(None))).count();
            if def.cols.iter().any(|col| col.more) {
                let label = match (row.open, set) {
                    (true, _) => t::SET_LESS.to_string(),
                    (false, 0) => t::SET_MORE.to_string(),
                    (false, n) => format!("{} ({n})", t::SET_MORE),
                };
                if ui.small_button(label).on_hover_text(t::SET_MORE_TIP).clicked() {
                    row.open = !row.open;
                }
            }
            if ui.add_enabled(i > 0, egui::Button::new(t::SET_UP).small()).on_hover_text(t::SET_UP_TIP).clicked() {
                act = Some(Act::Up(i));
            }
            if ui.small_button(t::SET_REMOVE).clicked() {
                act = Some(Act::Remove(i));
            }
        });
        if row.open {
            ui.indent(("set_more", li, i), |ui| {
                egui::Grid::new(("set_more_grid", li, i)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    for (c, col) in def.cols.iter().enumerate().filter(|(_, col)| col.more) {
                        ui.label(RichText::new(col.key).monospace()).on_hover_text(col.tip);
                        cell_ui(ui, col.kind, false, (1 + li, i, c), side, t::SET_NOT_SET, col.width, &mut row.cells[c]);
                        ui.end_row();
                    }
                });
            });
        }
    }
    match act {
        Some(Act::Up(i)) => rows.swap(i, i - 1),
        Some(Act::Remove(i)) => {
            rows.remove(i);
        }
        None => {}
    }
    browsed.map(|r| r.map_err(|e| format!("{e:#}")))
}

/// The path a symbol map chosen in a file dialog is written as: its path from the project's
/// folder (`scaffold::path_from`), wherever it is, since the settings copy nothing. With a
/// note when the path is a full one, which another machine won't have.
fn symbol_map_path(root: &Path, picked: &Path) -> anyhow::Result<(String, Option<String>)> {
    let path = dj_core::scaffold::path_from(root, picked)?;
    let note = Path::new(&path).is_absolute().then(|| format!("{path} shares no folder with the project, so it is written in full: it only works where the file is in that place."));
    Ok((path, note))
}

/// Every control a port can have, as `[[ports]]` names them, in the order they're listed:
/// the joypad's buttons, then each stick's axes, each followed by its two directions.
fn all_controls() -> Vec<InputKey> {
    let mut out: Vec<InputKey> = (0..JOYPAD.len() as u32).map(|id| InputKey { port: 0, device: DEVICE_JOYPAD, index: 0, id }).collect();
    for stick in 0..2 {
        for axis in 0..2 {
            let key = InputKey { port: 0, device: DEVICE_ANALOG, index: stick, id: axis };
            out.extend([key, direction(key, false), direction(key, true)]);
        }
    }
    out
}

/// The control a `hide` name or a `labels` chip (`NAME=text`) is about.
fn chip_control(chip: &str) -> Option<InputKey> {
    control_from_name(0, chip.split('=').next()?)
}

fn chips(cell: &Cell) -> Vec<String> {
    cell.value.as_ref().and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn set_chips(cell: &mut Cell, chips: Vec<String>) {
    cell.value = (!chips.is_empty()).then(|| toml::Value::Array(chips.into_iter().map(toml::Value::String).collect()));
}

/// The controls a port's table lists, each with the core's name for it: those the core
/// names (a stick's directions with its axes) and those the file labels or hides. For a
/// core that names none on the port (or isn't loaded), every joypad button.
fn port_controls(core: &[(InputKey, String)], port: u32, row: &Row) -> Vec<(InputKey, Option<String>)> {
    let named: std::collections::BTreeMap<InputKey, &str> = core.iter().filter(|(k, _)| k.port == port).map(|(k, n)| (InputKey { port: 0, ..*k }, n.as_str())).collect();
    let mentioned: Vec<InputKey> = chips(&row.cells[2]).iter().chain(&chips(&row.cells[3])).filter_map(|c| chip_control(c)).collect();
    all_controls()
        .into_iter()
        .filter(|c| {
            let axis = direction_of(*c).map(|(axis, _)| axis);
            mentioned.contains(c) || named.contains_key(&axis.unwrap_or(*c)) || (named.is_empty() && c.device == DEVICE_JOYPAD)
        })
        .map(|c| (c, named.get(&c).map(|n| n.to_string())))
        .collect()
}

/// The label a port's entry gives a control (as typed), and whether it hides it.
fn label_of(row: &Row, control: InputKey) -> String {
    chips(&row.cells[3]).iter().find(|c| chip_control(c) == Some(control)).and_then(|c| c.split_once('=')).map(|(_, text)| text.to_string()).unwrap_or_default()
}

fn hidden(row: &Row, control: InputKey) -> bool {
    chips(&row.cells[2]).iter().any(|c| chip_control(c) == Some(control))
}

/// Sets a control's label where it is in the entry's `labels` (or adds it); an empty one
/// removes it, and the core's name shows again.
fn set_label(row: &mut Row, control: InputKey, text: &str) {
    let mut all = chips(&row.cells[3]);
    let at = all.iter().position(|c| chip_control(c) == Some(control));
    let name = control_name(control).unwrap_or_default();
    match (at, text.trim().is_empty()) {
        (Some(i), true) => {
            all.remove(i);
        }
        (Some(i), false) => all[i] = format!("{}={text}", all[i].split('=').next().unwrap_or(&name)),
        (None, false) => all.push(format!("{name}={text}")),
        (None, true) => {}
    }
    set_chips(&mut row.cells[3], all);
}

fn set_hidden(row: &mut Row, control: InputKey, hide: bool) {
    let mut all = chips(&row.cells[2]);
    all.retain(|c| chip_control(c) != Some(control));
    if hide {
        all.push(control_name(control).unwrap_or_default());
    }
    set_chips(&mut row.cells[2], all);
}

/// `[[ports]]`: each port a section that opens, its name, device and Hidden tick on the line
/// that stays; inside, its number and device, then a table of its inputs: what the core calls
/// each, the project's label for it, whether the piano roll shows it, and the key that
/// plays it while recording.
fn ports_ui(ui: &mut egui::Ui, rows: &mut Vec<Row>, side: Side, li: usize, core: &[(InputKey, String)], core_known: bool, keys: &mut keys::KeymapEditor) {
    let cols = LISTS[li].cols;
    ui.label(RichText::new(if core_known { t::SET_PORTS_NOTE } else { t::SET_PORTS_NO_CORE }).weak().small());
    let mut remove = None;
    for (i, row) in rows.iter_mut().enumerate() {
        ui.add_space(4.0);
        let number = row.cells[0].now(Kind::Number).ok().flatten().and_then(|v| v.as_integer());
        let device = row.cells[1].value.as_ref().and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let is_hidden = row.cells[4].value == Some(true.into());
        let id = ui.make_persistent_id(("settings_port", li, i));
        // Open to start with: the first port, unless it is hidden.
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, i == 0 && !is_hidden);
        let header = state.show_header(ui, |ui| {
            let title = RichText::new(number.map_or_else(|| t::SET_PORT.to_string(), |n| format!("{} {n}", t::SET_PORT))).strong();
            ui.label(if is_hidden { title.weak() } else { title });
            ui.label(RichText::new(device).weak());
            let mut hide = is_hidden;
            if ui.checkbox(&mut hide, t::SET_PORT_HIDDEN).on_hover_text(cols[4].tip).changed() {
                row.cells[4].value = hide.then(|| true.into());
            }
        });
        header.body(|ui| {
            ui.horizontal(|ui| {
                ui.label(t::SET_PORT).on_hover_text(cols[0].tip);
                cell_ui(ui, cols[0].kind, false, (1 + li, i, 0), side, t::SET_NOT_SET, cols[0].width, &mut row.cells[0]);
                ui.label(t::SET_DEVICE).on_hover_text(cols[1].tip);
                cell_ui(ui, cols[1].kind, false, (1 + li, i, 1), side, t::SET_NOT_SET, cols[1].width, &mut row.cells[1]);
                if ui.small_button(t::SET_REMOVE_PORT).clicked() {
                    remove = Some(i);
                }
            });
            // The port's number in the file counts from 1; the core's from 0.
            let Some(port) = number.and_then(|n| u32::try_from(n - 1).ok()) else { return };
            egui::Grid::new(("settings_inputs", li, i)).num_columns(5).spacing([14.0, 3.0]).striped(true).show(ui, |ui| {
                for (head, tip) in [(t::SET_IN_INPUT, t::SET_IN_INPUT_TIP), (t::SET_IN_CORE, ""), (t::SET_IN_LABEL, t::SET_IN_LABEL_TIP), (t::SET_IN_SHOW, t::SET_IN_SHOW_TIP), (t::SET_IN_KEY, t::SET_IN_KEY_TIP)] {
                    let head = ui.label(RichText::new(head).weak().small());
                    if !tip.is_empty() {
                        head.on_hover_text(tip);
                    }
                }
                ui.end_row();
                for (n, (control, core_name)) in port_controls(core, port, row).into_iter().enumerate() {
                    let name = control_name(control).unwrap_or_default();
                    let direction = direction_of(control).is_some();
                    ui.label(RichText::new(if direction { format!("  {name}") } else { name }).monospace()).on_hover_text(if direction { t::SET_IN_DIRECTION_TIP } else { t::SET_IN_INPUT_TIP });
                    ui.label(RichText::new(core_name.as_deref().unwrap_or("")).weak());
                    let mut label = label_of(row, control);
                    let hint = RichText::new(if direction { t::SET_IN_NO_BUTTON } else { core_name.as_deref().unwrap_or(t::SET_IN_NO_NAME) }).weak();
                    // A set size: a table's cell would squeeze the box to a few letters.
                    let edit = egui::TextEdit::singleline(&mut label).id_salt(("set_label", li, i, n)).hint_text(hint);
                    if ui.add_sized(egui::vec2(220.0, ui.spacing().interact_size.y), edit).changed() {
                        set_label(row, control, &label);
                    }
                    let mut show = !hidden(row, control);
                    if ui.checkbox(&mut show, "").on_hover_text(t::SET_IN_SHOW_TIP).changed() {
                        set_hidden(row, control, !show);
                    }
                    // A button or a stick's direction takes a key; a stick's axis doesn't.
                    match record::control_id(control) {
                        Some(id) => {
                            ui.horizontal(|ui| key_cell(ui, keys, Slot::Button(id)));
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
    }
}

/// `unset_label` for a core's option: the default is the core's own.
fn option_unset_label(side: Side, shared: bool, default: Option<&str>) -> String {
    let with = |word: &str, value: Option<&str>| value.map_or_else(|| word.to_string(), |v| format!("{word} ({v})"));
    match side {
        Side::Local if shared => t::SET_INHERIT.to_string(),
        _ => with(t::SET_CORE_DEFAULT, default),
    }
}

/// The value an options cell (`Kind::Map`, chips of `NAME=value`) has for an option.
fn chip_get(cell: &Cell, name: &str) -> Option<String> {
    cell.value.as_ref()?.as_array()?.iter().filter_map(|x| x.as_str()?.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim().to_string())
}

/// Sets or clears an option in an options cell, where it was among the others.
fn chip_set(cell: &mut Cell, name: &str, value: Option<&str>) {
    let mut chips: Vec<String> = cell.value.as_ref().and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let at = chips.iter().position(|c| c.split_once('=').is_some_and(|(n, _)| n.trim() == name));
    match (at, value) {
        (Some(i), Some(v)) => chips[i] = format!("{name}={v}"),
        (Some(i), None) => {
            chips.remove(i);
        }
        (None, Some(v)) => chips.push(format!("{name}={v}")),
        (None, None) => {}
    }
    cell.value = (!chips.is_empty()).then(|| toml::Value::Array(chips.into_iter().map(toml::Value::String).collect()));
}

/// A comparison core's options as menus of the values the loaded core takes: a row per
/// option the core has or a file sets, kept in the entry's options cells.
fn compare_options_ui(ui: &mut egui::Ui, i: usize, shared: bool, cells: &mut [Cell; 2], core: &CoreOptions, cell_width: f32) {
    let mut names: std::collections::BTreeSet<String> = core.keys().cloned().collect();
    for cell in cells.iter() {
        names.extend(cell.value.as_ref().and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str()?.split_once('=')).map(|(n, _)| n.trim().to_string()));
    }
    for (n, name) in names.iter().enumerate() {
        let known = core.get(name);
        let label = RichText::new(format!("  {name}")).monospace().small();
        ui.label(if known.is_some() { label } else { label.weak() }).on_hover_text(match known {
            Some((default, _)) => format!("The core's default: {default}"),
            None => t::SET_OPTION_UNREAD.to_string(),
        });
        ui.horizontal(|ui| {
            for side in [Side::Project, Side::Local] {
                // One option of the cell, as a cell of its own for the menu and its mark.
                let orig = cells[side as usize].orig.as_ref().and_then(|t| t.get(name)).cloned();
                let mut one = Cell { value: chip_get(&cells[side as usize], name).map(toml::Value::String), orig, ..Cell::default() };
                let was = one.value.clone();
                let unset = option_unset_label(side, shared, known.map(|(d, _)| d.as_str()));
                let unset = unset.as_str();
                let values = known.map(|(_, v)| v.as_slice()).unwrap_or_default();
                let kind = if values.is_empty() { Kind::Text } else { Kind::Choice(&[]) };
                if kind == Kind::Text {
                    one.text = was.as_ref().and_then(|v| v.as_str()).unwrap_or_default().to_string();
                }
                ui.add_enabled_ui(shared || side == Side::Local, |ui| cell_ui_with(ui, kind, false, (300 + i, n, 0), side, unset, cell_width, &mut one, values));
                let now = one.now(kind).ok().flatten();
                if now != was {
                    chip_set(&mut cells[side as usize], name, now.as_ref().and_then(|v| v.as_str()));
                }
                ui.add_space(18.0);
            }
        });
    }
}

/// `[[compare]]`: each comparison core a section that opens, its name on the line that stays;
/// inside, a row per key with the project's cell and this machine's.
fn compare_ui(ui: &mut egui::Ui, d: &mut Settings) {
    #[allow(non_snake_case)]
    let CELL = cell_width(ui);
    ui.label(RichText::new(t::SET_COMPARE_NOTE).weak().small());
    let mut remove = None;
    let loaded = d.compare_core.clone();
    for (i, entry) in d.compare.entries.iter_mut().enumerate() {
        // The loaded core is this entry, by the name the files have for it.
        let core = loaded.as_ref().filter(|(name, _)| *name == entry.name.trim()).map(|(_, o)| o);
        ui.add_space(4.0);
        let id = ui.make_persistent_id(("settings_compare", i));
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let header = state.show_header(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut entry.name).id_salt(("set_compare_name", i)).hint_text(t::SET_COMPARE_NAME_HINT).desired_width(220.0)).on_hover_text(t::SET_TIP_COMPARE_NAME);
            ui.checkbox(&mut entry.shared, t::SET_COMPARE_SHARED).on_hover_text(t::SET_TIP_COMPARE_SHARED);
            if ui.small_button(t::SET_REMOVE).on_hover_text(t::SET_COMPARE_REMOVE_TIP).clicked() {
                remove = Some(i);
            }
        });
        let shared = entry.shared;
        header.body(|ui| {
            file_heads(ui, &[Side::Project, Side::Local], CELL);
            for (c, ((key, kind, tip), cells)) in COMPARE_KEYS.iter().zip(&mut entry.cells).enumerate() {
                ui.add_space(3.0);
                ui.label(RichText::new(*key).monospace()).on_hover_text(*tip);
                if *key == "options" {
                    if let Some(core) = core {
                        compare_options_ui(ui, i, shared, cells, core, CELL);
                        continue;
                    }
                }
                ui.horizontal(|ui| {
                    for side in [Side::Project, Side::Local] {
                        // An entry of this machine's alone has nothing in the project: its
                        // empty cells are the defaults.
                        let unset = unset_label(if shared { side } else { Side::Project }, true, default_of(&["compare", key]));
                        ui.add_enabled_ui(shared || side == Side::Local, |ui| cell_ui(ui, *kind, false, (200 + i, c, 0), side, &unset, CELL, &mut cells[side as usize]));
                        // The room a comment mark has in the other sections.
                        ui.add_space(18.0);
                    }
                    // The core's library is where this machine has it.
                    if *key == "path" && ui.small_button(t::NEW_BROWSE).on_hover_text(t::SET_COMPARE_BROWSE_TIP).clicked() {
                        if let Some(f) = rfd::FileDialog::new().set_title(t::CHOOSE_THE_LIBRETRO_CORE).add_filter(t::LIBRETRO_CORE, &["so", "dylib", "dll"]).pick_file() {
                            cells[1].text = f.display().to_string();
                        }
                    }
                });
            }
            if core.is_none() {
                ui.label(RichText::new(t::SET_COMPARE_OPTIONS_NOT_LOADED).weak().small());
            }
            if !entry.extra[0].is_empty() || !entry.extra[1].is_empty() {
                let keys: Vec<&str> = entry.extra.iter().flat_map(|t| t.keys().map(String::as_str)).collect();
                ui.add_space(3.0);
                ui.label(RichText::new(format!("Also set, and edited in the files: {}", keys.join(", "))).weak().small());
            }
        });
    }
    if let Some(i) = remove {
        d.compare.entries.remove(i);
    }
    ui.add_space(4.0);
    let add = ui.horizontal(|ui| {
        let project = ui.button(t::SET_COMPARE_ADD).on_hover_text(t::SET_TIP_COMPARE_ADD).clicked();
        let local = ui.button(t::SET_COMPARE_ADD_LOCAL).on_hover_text(t::SET_TIP_COMPARE_ADD_LOCAL).clicked();
        if project { Some(true) } else if local { Some(false) } else { None }
    });
    if let Some(shared) = add.inner {
        let mut n = 1;
        let name = loop {
            let name = if n == 1 { t::SET_COMPARE_NEW.to_string() } else { format!("{} {n}", t::SET_COMPARE_NEW) };
            if !d.compare.entries.iter().any(|e| e.name == name) {
                break name;
            }
            n += 1;
        };
        d.compare.entries.push(CompareEntry::new(name, shared));
    }
}

/// A list's section: which file's list is shown, then a row per entry, with the keys few
/// entries set in rows that open under it.
fn list_ui(ui: &mut egui::Ui, d: &mut Settings, li: usize) {
    let (inputs, core_known) = (d.core_inputs.clone(), d.core_known);
    let def = &LISTS[li];
    let is_ports = def.path == ["ports"];
    let Settings { lists, keys, note, failed, root, .. } = d;
    let state = &mut lists[li];
    let accent = ui.visuals().hyperlink_color;
    if is_ports {
        // The project's ports are what the window edits: labels and what is shown are the
        // project's, and the keys are this machine's whatever the port.
        state.side = Side::Project;
        if state.orig[1].is_some() {
            ui.label(RichText::new(t::SET_PORTS_LOCAL_LIST).small().color(ui.visuals().warn_fg_color));
        }
    }
    if !is_ports {
        ui.horizontal(|ui| {
        for side in [Side::Project, Side::Local] {
            let label = if side == Side::Project { t::SET_COL_PROJECT } else { t::SET_COL_LOCAL };
            if ui.selectable_label(state.side == side, label).clicked() {
                state.side = side;
            }
            if state.changed(def, side) {
                dot(ui, Some(accent), egui::Sense::hover()).on_hover_text(t::SET_LIST_CHANGED);
            } else {
                dot(ui, None, egui::Sense::hover());
            }
        }
        });
    }
    let side = state.side;
    let changed = state.changed(def, side);
    ui.add_space(2.0);

    if state.rows[side as usize].is_none() {
        ui.label(RichText::new(side.unset()).weak());
        ui.label(RichText::new(if side == Side::Local { t::SET_LIST_INHERITS } else { t::SET_LIST_NOT_SET }).weak().small());
        ui.horizontal(|ui| {
            if ui.button(if side == Side::Local { t::SET_LIST_OWN } else { t::SET_ADD_ENTRY }).clicked() {
                // This machine starts from the project's list, as the form has it.
                let start = if side == Side::Local { state.rows[0].clone().unwrap_or_default() } else { vec![] };
                state.rows[side as usize] = Some(if start.is_empty() { vec![ListState::new_row(def, &[])] } else { start });
            }
            if changed && ui.button(t::SET_PUT_BACK).clicked() {
                state.revert(def, side);
            }
        });
        return;
    }

    let rows = state.rows[side as usize].as_mut().expect("checked above");
    if is_ports {
        ports_ui(ui, rows, side, li, &inputs, core_known, keys);
    } else {
        match rows_ui(ui, def, rows, side, li, root) {
            Some(Ok(said)) => (*note, *failed) = (said, None),
            Some(Err(e)) => (*note, *failed) = (None, Some(e)),
            None => {}
        }
    }
    ui.add_space(4.0);
    let (mut add, mut inherit, mut put_back) = (false, false, false);
    ui.horizontal(|ui| {
        add = ui.button(if def.path == ["ports"] { t::SET_ADD_PORT } else { t::SET_ADD_ENTRY }).clicked();
        inherit = side == Side::Local && ui.button(t::SET_BACK_TO_INHERIT).on_hover_text(t::SET_LIST_INHERITS).clicked();
        put_back = changed && ui.button(t::SET_PUT_BACK).clicked();
    });
    if add {
        let new = ListState::new_row(def, rows);
        rows.push(new);
    }
    if put_back {
        state.revert(def, side);
    } else if inherit {
        state.rows[side as usize] = None;
    }
    if is_ports {
        // The two keys that aren't inputs, and the way back to the keys dj starts with.
        ui.add_space(6.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(t::SET_RECORDING_KEYS).strong());
            ui.label(t::SET_KEY_COMMIT).on_hover_text(t::COMMIT_ONE_FRAME_TIP);
            key_cell(ui, keys, Slot::Commit);
            ui.label(t::SET_KEY_REWIND).on_hover_text(t::REWIND_ONE_FRAME_TIP);
            key_cell(ui, keys, Slot::Rewind);
            if ui.add_enabled(!keys.draft.game_eq(&keys::Keymap::default()), egui::Button::new(t::SET_DEFAULT_KEYS)).on_hover_text(t::SET_DEFAULT_KEYS_TIP).clicked() {
                keys.draft.default_game();
                keys.waiting = None;
            }
        });
    }
}

/// The comment that is open, under the table: which setting and file it is on, and its text.
fn comment_editor(ui: &mut egui::Ui, d: &mut Settings) {
    let Some(editing) = d.editing else { return };
    let (title, text) = match editing {
        CommentOf::Cell(i, side) => (format!("Comment on {} in {}", DEFS[i].path.join("."), side.file()), &mut d.cells[i][side as usize].comment),
        CommentOf::Option(i, side) => match d.options.get_mut(i) {
            Some(row) => (format!("Comment on core.options.{} in {}", row.key, side.file()), &mut row.cells[side as usize].comment),
            None => return,
        },
        CommentOf::Section(s) => (format!("Comment on [{}] in config.toml", SECTIONS[s].1.map(|p| p.join(".")).unwrap_or_default()), &mut d.section_comments[s].1),
    };
    ui.add_space(6.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).small().weak());
        if ui.small_button(t::SET_COMMENT_DONE).clicked() {
            d.editing = None;
        }
    });
    ui.add(egui::TextEdit::multiline(text).id_salt("set_comment").desired_rows(3).desired_width(f32::INFINITY).hint_text(t::SET_COMMENT_HINT));
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "format = 1\n# The title, as on the box.\nname = \"Game\"\n\n[rom]\nsha256 = \"aa\"\nfile = \"game.nes\"\n\n# Pinned.\n[core]\nname = \"mesen\"\nbuild = \"mesen@1\"   # from the connector\n\n[[ports]]\nport = 1\ndevice = \"JOYPAD\"\n\n[hash]\nregions = [\"RAM\"]\n\n[cache]\npreset = \"small\"\npage_kb = \"whole\"\n";
    const LOCAL: &str = "# Mine.\ndatabase = false\n\n[rom]\npath = \"/roms/game.nes\"\n";

    fn form() -> (TomlFile, TomlFile, Settings) {
        let config = TomlFile::parse(Path::new("config.toml"), CONFIG).unwrap();
        let local = TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap();
        let s = Settings::from_files(&config, &local);
        (config, local, s)
    }

    fn row(path: &[&str]) -> usize {
        DEFS.iter().position(|d| d.path == path).unwrap()
    }

    #[test]
    fn empty_cells_name_the_value_that_holds() {
        // This machine's own settings: the default.
        assert_eq!(unset_label(Side::Local, false, default_of(&["record", "overwrite"])), "default (on)");
        assert_eq!(unset_label(Side::Local, false, None), "default");
        // A project's cell: the default, or that nothing sets it.
        assert_eq!(unset_label(Side::Project, true, default_of(&["cache", "preset"])), "default (small)");
        assert_eq!(unset_label(Side::Project, true, default_of(&["rom", "file"])), "not set");
        // This machine's cell beside it: what it inherits is in that cell.
        assert_eq!(unset_label(Side::Local, true, default_of(&["rom", "shareable"])), "inherit");
        // A core's option.
        assert_eq!(option_unset_label(Side::Project, true, Some("enabled")), "core's default (enabled)");
        assert_eq!(option_unset_label(Side::Local, true, Some("enabled")), "inherit");
        assert_eq!(option_unset_label(Side::Local, false, None), "core's default");
        // Every boolean and choice has a default to name.
        for d in DEFS.iter().filter(|d| matches!(d.kind, Kind::Bool | Kind::Choice(_))) {
            assert!(default_of(d.path).is_some(), "{:?}", d.path);
        }
    }

    #[test]
    fn every_section_has_settings() {
        for s in 0..SECTIONS.len() {
            assert!(s == OPTIONS || s == COMPARE || s == SHORTCUTS || DEFS.iter().any(|d| d.section == s) || LISTS.iter().any(|l| l.section == s), "{}", SECTIONS[s].0);
        }
        // Every section is reached from the list of sections, once.
        let mut reached: Vec<usize> = LISTED.iter().flat_map(|s| shown_with(*s).iter().copied()).collect();
        reached.sort();
        assert!(reached.iter().copied().eq(0..SECTIONS.len()));
        let mut listed = ORDER;
        listed.sort();
        assert!(listed.iter().copied().eq(0..SECTIONS.len()));
        assert!(DEFS.iter().all(|d| d.section < SECTIONS.len() && !d.tip.is_empty()));
    }

    #[test]
    fn the_form_reads_both_files() {
        let (_, _, s) = form();
        assert_eq!(s.pending_in(None), Pending::default());
        let name = &s.cells[row(&["name"])];
        assert_eq!((name[0].text.as_str(), name[0].comment.as_str()), ("Game", "The title, as on the box."));
        // This machine has no name of its own: the cell is empty, which shows "inherit".
        assert!(name[1].text.is_empty() && name[1].orig.is_none());
        assert_eq!(s.cells[row(&["rom", "path"])][1].text, "/roms/game.nes");
        assert_eq!(s.cells[row(&["database"])][1].comment, "Mine.");
        assert_eq!(s.section_comments[2], ("Pinned.".to_string(), "Pinned.".to_string(), true));
        // A value of another kind than the setting's is shown and left alone.
        let page = &s.cells[row(&["cache", "page_kb"])][0];
        assert!(page.foreign && !page.changed(Kind::Number));
    }

    #[test]
    fn changes_are_counted_and_written_in_place() {
        let (mut config, mut local, mut s) = form();
        s.cells[row(&["core", "build"])][0].text = "mesen@2".into();
        s.cells[row(&["name"])][1].text = "Mine".into();
        s.cells[row(&["database"])][1].value = None;
        s.cells[row(&["hash", "regions"])][0].value = Some(toml::Value::Array(vec!["RAM".into(), "SRAM".into()]));
        s.cells[row(&["name"])][0].comment = "The title.".into();
        s.cells[row(&["max_memory_mb"])][1].text = "many".into();
        s.section_comments[1].1 = "The cartridge.".into();

        let p = s.pending_in(None);
        assert_eq!((p.changes, p.locked), (7, 2));
        assert_eq!(p.invalid.as_deref(), Some("max_memory_mb: `many` isn't a number"));
        assert_eq!(s.pending_in(Some(2)).changes, 1);
        assert!(s.apply(&mut TomlFile::parse(Path::new("c"), CONFIG).unwrap(), &mut TomlFile::parse(Path::new("l"), LOCAL).unwrap()).is_err());

        s.cells[row(&["max_memory_mb"])][1].text = "256".into();
        s.apply(&mut config, &mut local).unwrap();
        let expected = CONFIG
            .replace("# The title, as on the box.", "# The title.")
            .replace("\n[rom]", "\n# The cartridge.\n[rom]")
            .replace("\"mesen@1\"   # from the connector", "\"mesen@2\"   # from the connector")
            .replace("[\"RAM\"]", "[\"RAM\", \"SRAM\"]");
        assert_eq!(config.text(), expected);
        // `database` went and took its comment; the new keys are at the top of the file.
        assert_eq!(local.text(), "name = \"Mine\"\nmax_memory_mb = 256\n\n[rom]\npath = \"/roms/game.nes\"\n");
        // (Without the fixture's value of the wrong kind, which no project could open with.)
        dj_core::project::check_settings(&config.text().replace("page_kb = \"whole\"\n", ""), &local.text()).unwrap();

        // Putting a cell back leaves nothing to save.
        let (_, _, mut s) = form();
        s.cells[row(&["name"])][0].text = "Other".into();
        s.cells[row(&["name"])][0].comment = "x".into();
        assert_eq!(s.pending_in(None).changes, 1);
        s.cells[row(&["name"])][0].revert(Kind::Text);
        assert_eq!(s.pending_in(None), Pending::default());
    }

    #[test]
    fn lists_of_tables() {
        let config = CONFIG.replace("page_kb = \"whole\"\n", "").replace("device = \"JOYPAD\"\n", "device = \"JOYPAD\"   # the pad\nlabels = { A = \"Jump\" }\nturbo = true\n") + "\n[[symbols]]\nfile = \"game.dbg\"\nformat = \"ca65-dbg\"\nrom_header = 0x10\n";
        let mut config = TomlFile::parse(Path::new("config.toml"), &config).unwrap();
        let mut local = TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap();
        let before = config.text();
        let mut s = Settings::from_files(&config, &local);
        assert_eq!(s.pending_in(None), Pending::default());
        // This machine has neither list: it inherits both.
        assert!(s.lists[0].rows[1].is_none() && s.lists[1].rows[1].is_none());
        let port = &s.lists[0].rows[0].as_ref().unwrap()[0];
        assert_eq!(port.cells[3].value, Some(toml::Value::Array(vec!["A=Jump".into()])));
        assert!(port.extra.contains_key("turbo"));

        // A label added, a second port, and the symbol map's format changed.
        let ports = s.lists[0].rows[0].as_mut().unwrap();
        ports[0].cells[3].value = Some(toml::Value::Array(vec!["A=Jump".into(), "B = Fire".into()]));
        let new = ListState::new_row(&LISTS[0], ports);
        ports.push(new);
        s.lists[1].rows[0].as_mut().unwrap()[0].cells[1].value = Some("elf".into());
        // This machine gets a list of its own.
        s.lists[1].rows[1] = Some(vec![ListState::new_row(&LISTS[1], &[])]);
        let p = s.pending_in(None);
        assert_eq!(p.changes, 3);
        assert_eq!(p.invalid.as_deref(), Some("symbols, entry 1: `file` is needed"));
        assert_eq!(s.pending_in(Some(8)).changes, 1);
        let mine = &mut s.lists[1].rows[1].as_mut().unwrap()[0];
        mine.cells[0].text = "mine.mlb".into();
        mine.cells[1].value = Some("mesen-mlb".into());
        mine.cells[4].text = "0x8000".into();

        s.apply(&mut config, &mut local).unwrap();
        let text = config.text();
        // What the form has no column for, and what is written beside a value, stay.
        assert!(text.contains("device = \"JOYPAD\"   # the pad\nlabels = { A = \"Jump\", B = \"Fire\" }\nturbo = true\n"), "{text}");
        assert!(text.contains("\n[[ports]]\nport = 2\ndevice = \"JOYPAD\"\n"), "{text}");
        assert!(text.contains("format = \"elf\"\nrom_header = 0x10\n"), "{text}");
        assert!(local.text().ends_with("\n[[symbols]]\nfile = \"mine.mlb\"\nformat = \"mesen-mlb\"\ncpu_base = 32768\n"), "{}", local.text());
        dj_core::project::check_settings(&text, &local.text()).unwrap();

        // Back to what the file has: nothing to save, and the file as it was.
        s.lists[0].revert(&LISTS[0], Side::Project);
        s.lists[1].revert(&LISTS[1], Side::Project);
        s.lists[1].rows[1] = None;
        assert_eq!(s.pending_in(None), Pending::default());
        let mut again = TomlFile::parse(Path::new("config.toml"), &before).unwrap();
        s.apply(&mut again, &mut TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap()).unwrap();
        assert_eq!(again.text(), before);
    }

    #[test]
    fn a_ports_inputs() {
        let text = CONFIG.replace("page_kb = \"whole\"\n", "").replace("device = \"JOYPAD\"\n", "device = \"JOYPAD\"\nhide = [\"x\"]\n\n[ports.labels]\nB = \"A\"\n\"RIGHT Y-\" = \"C Up\"\n");
        let mut config = TomlFile::parse(Path::new("config.toml"), &text).unwrap();
        let mut local = TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap();
        let mut s = Settings::from_files(&config, &local);
        let key = |name: &str| control_from_name(0, name).unwrap();
        let names = |list: &[(InputKey, Option<String>)]| list.iter().map(|(k, _)| control_name(*k).unwrap()).collect::<Vec<_>>();
        let row = &s.lists[0].rows[0].as_ref().unwrap()[0];
        assert_eq!((label_of(row, key("B")), label_of(row, key("RIGHT Y-")), label_of(row, key("A"))), ("A".to_string(), "C Up".to_string(), String::new()));
        assert!(hidden(row, key("X")) && !hidden(row, key("B")));

        // A core that names nothing: every joypad button, and what the file mentions.
        let listed = names(&port_controls(&[], 0, row));
        assert_eq!(listed.len(), 17);
        assert_eq!(listed.last().map(String::as_str), Some("RIGHT Y-"));
        // A core that names its inputs: those, a named stick's directions, and the file's.
        let core = vec![(InputKey { port: 0, ..key("B") }, "A Button".to_string()), (InputKey { port: 0, ..key("LEFT X") }, "Stick X".to_string()), (InputKey { port: 1, ..key("Y") }, "other port".to_string())];
        let listed = port_controls(&core, 0, row);
        assert_eq!(names(&listed), ["B", "X", "LEFT X", "LEFT X-", "LEFT X+", "RIGHT Y-"]);
        assert_eq!(listed[0].1.as_deref(), Some("A Button"));
        assert_eq!(names(&port_controls(&core, 1, &ListState::new_row(&LISTS[0], &[]))), ["Y"]);

        // A label changed, one added, one removed; X shown again and START hidden.
        let row = &mut s.lists[0].rows[0].as_mut().unwrap()[0];
        set_label(row, key("B"), "Jump");
        set_label(row, key("L2"), "Z");
        set_label(row, key("RIGHT Y-"), " ");
        set_hidden(row, key("X"), false);
        set_hidden(row, key("START"), true);
        assert_eq!(s.pending_in(Some(8)).changes, 1);
        s.apply(&mut config, &mut local).unwrap();
        let out = config.text();
        assert!(out.contains("hide = [\"START\"]\n\n[ports.labels]\nB = \"Jump\"\nL2 = \"Z\"\n"), "{out}");
        assert!(!out.contains("C Up"), "{out}");
        dj_core::project::check_settings(&out, &local.text()).unwrap();
    }

    #[test]
    fn a_hidden_port_and_the_keys() {
        let mut config = TomlFile::parse(Path::new("config.toml"), &CONFIG.replace("page_kb = \"whole\"\n", "")).unwrap();
        let mut local = TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap();
        let mut s = Settings::from_files(&config, &local);
        // No [keyboard] in the file: the keys dj starts with, and nothing to save.
        assert_eq!(s.keys.draft, keys::Keymap::default());
        assert_eq!(s.pending_in(None), Pending::default());

        s.lists[0].rows[0].as_mut().unwrap()[0].cells[4].value = Some(true.into());
        // K was A's key: on L2 it leaves A.
        let (a, l2) = (record::control_id(control_from_name(0, "A").unwrap()).unwrap(), record::control_id(control_from_name(0, "L2").unwrap()).unwrap());
        s.keys.assign(Slot::Button(l2), Some((egui::Key::K, egui::Modifiers::NONE)));
        assert_eq!((s.keys.key(Slot::Button(a)), s.keys.key(Slot::Button(l2))), (None, Some(egui::Key::K)));
        assert_eq!(s.pending_in(Some(CONTROLLERS)).changes, 2);
        s.apply(&mut config, &mut local).unwrap();
        assert!(config.text().contains("[[ports]]\nport = 1\ndevice = \"JOYPAD\"\nhidden = true\n"), "{}", config.text());
        assert!(local.text().contains("[keyboard]") && local.text().contains("L2 = \"K\""), "{}", local.text());
        dj_core::project::check_settings(&config.text(), &local.text()).unwrap();
        // Read back, the form has the same keys and nothing to save.
        let again = Settings::from_files(&config, &local);
        assert_eq!(again.keys.draft, s.keys.draft);
        assert_eq!(again.pending_in(None), Pending::default());
    }

    #[test]
    fn a_browsed_symbol_map() {
        let tmp = std::env::temp_dir().join(format!("dj-gui-symbols-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("repo").join(".dj");
        std::fs::create_dir_all(root.join("maps")).unwrap();
        std::fs::create_dir_all(tmp.join("repo/build")).unwrap();
        std::fs::write(root.join("maps/game.dbg"), "").unwrap();
        std::fs::write(tmp.join("repo/build/game.dbg"), "").unwrap();
        // In the project's folder, and beside it: the path from the folder. Nothing is copied.
        assert_eq!(symbol_map_path(&root, &root.join("maps/game.dbg")).unwrap(), ("maps/game.dbg".to_string(), None));
        assert_eq!(symbol_map_path(&root, &tmp.join("repo/build/game.dbg")).unwrap(), ("../build/game.dbg".to_string(), None));
        assert!(!root.join("symbols").exists());
        assert!(symbol_map_path(&root, &tmp.join("repo/build/none.dbg")).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn comparison_cores_and_decoders() {
        let text = CONFIG.replace("page_kb = \"whole\"\n", "") + "\n# The port.\n[[compare]]\nname = \"decomp\"\nsync = \"events\"\npreroll = 2\n\n[compare.options]\nfast = \"1\"\n\n[[decoders]]\npath = \"decoders/z80\"\n";
        let mut config = TomlFile::parse(Path::new("config.toml"), &text).unwrap();
        let mut local = TomlFile::parse(Path::new("local.toml"), &(LOCAL.to_string() + "\n[[compare]]\nname = \"decomp\"\npath = \"/build/decomp.so\"\n")).unwrap();
        let before = (config.text(), local.text());
        let mut s = Settings::from_files(&config, &local);
        assert_eq!(s.pending_in(None), Pending::default());
        // One entry, from both files: the project's sync and options, this machine's path.
        assert_eq!(s.compare.entries.len(), 1);
        let e = &s.compare.entries[0];
        assert_eq!((e.name.as_str(), e.cells[0][1].text.as_str(), e.cells[2][0].value.clone(), e.in_file), ("decomp", "/build/decomp.so", Some("events".into()), [true, true]));
        assert_eq!((e.cells[4][0].value.clone(), e.extra[0].is_empty()), (Some(toml::Value::Array(vec!["fast=1".into()])), true));
        assert_eq!(s.lists[2].rows[0].as_ref().unwrap()[0].cells[0].text, "decoders/z80");

        // The pre-roll changed for everyone, a second core added, a decoder pinned.
        s.compare.entries[0].cells[3][0].text = "4".into();
        s.compare.entries.push(CompareEntry::new("decomp".into(), true));
        assert_eq!(s.pending_in(Some(COMPARE)).invalid.as_deref(), Some("compare, two entries are named `decomp`"));
        s.compare.entries[1].name = "other build".into();
        s.compare.entries[1].cells[0][1].text = "/build/other.so".into();
        s.compare.entries[1].cells[2][0].value = Some("state".into());
        s.lists[2].rows[0].as_mut().unwrap()[0].cells[1].text = "abc".into();
        let p = s.pending_in(None);
        assert_eq!((p.changes, p.invalid), (3, None));
        s.apply(&mut config, &mut local).unwrap();
        let out = config.text();
        assert!(out.contains("# The port.\n[[compare]]\nname = \"decomp\"\nsync = \"events\"\npreroll = 4\n\n[compare.options]\nfast = \"1\"\n"), "{out}");
        assert!(out.contains("[[compare]]\nname = \"other build\"\nsync = \"state\"\n") && out.contains("path = \"decoders/z80\"\nsha256 = \"abc\"\n"), "{out}");
        assert!(local.text().ends_with("[[compare]]\nname = \"decomp\"\npath = \"/build/decomp.so\"\n\n[[compare]]\nname = \"other build\"\npath = \"/build/other.so\"\n"), "{}", local.text());
        dj_core::project::check_settings(&out, &local.text()).unwrap();

        // What a core loads and its options: `content` a boolean or a file, the options
        // each file's own.
        let mut s = Settings::from_files(&config, &local);
        s.compare.entries[0].cells[1][0].text = "false".into();
        s.compare.entries[0].cells[1][1].text = "roms/other.nes".into();
        s.compare.entries[0].cells[4][0].value = Some(toml::Value::Array(vec!["fast=1".into(), "region=pal".into()]));
        s.compare.entries[0].cells[4][1].value = Some(toml::Value::Array(vec!["fast=0".into()]));
        assert_eq!(s.pending_in(Some(COMPARE)).changes, 2);
        s.apply(&mut config, &mut local).unwrap();
        let read = |f: &TomlFile| f.get(&["compare"]).unwrap().as_array().unwrap()[0].clone();
        assert_eq!((read(&config)["content"].clone(), read(&config)["options"]["region"].as_str(), read(&config)["options"]["fast"].as_str()), (false.into(), Some("pal"), Some("1")));
        assert_eq!((read(&local)["content"].as_str(), read(&local)["options"]["fast"].as_str()), (Some("roms/other.nes"), Some("0")));
        assert!(config.text().contains("# The port.\n[[compare]]"), "{}", config.text());
        dj_core::project::check_settings(&config.text(), &local.text()).unwrap();
        let s = Settings::from_files(&config, &local);
        assert_eq!((s.compare.entries[0].cells[1][0].text.as_str(), s.pending_in(None)), ("false", Pending::default()));

        // An option of the cell, as the menus set and clear it.
        let mut cell = s.compare.entries[0].cells[4][0].clone();
        assert_eq!((chip_get(&cell, "fast").as_deref(), chip_get(&cell, "region").as_deref(), chip_get(&cell, "none")), (Some("1"), Some("pal"), None));
        chip_set(&mut cell, "fast", Some("0"));
        chip_set(&mut cell, "video", Some("ntsc"));
        chip_set(&mut cell, "region", None);
        assert_eq!(cell.value, Some(toml::Value::Array(vec!["fast=0".into(), "video=ntsc".into()])));
        chip_set(&mut cell, "fast", None);
        chip_set(&mut cell, "video", None);
        assert_eq!(cell.now(Kind::Map), Ok(None));

        // A core of this machine's alone: all of it in local.toml, nothing in the project.
        let mut s = Settings::from_files(&config, &local);
        assert_eq!(s.compare.entries.iter().map(|e| e.shared).collect::<Vec<_>>(), [true, true]);
        let mut mine = CompareEntry::new("my build".into(), false);
        mine.cells[0][1].text = "/build/mine.so".into();
        mine.cells[2][1].value = Some("state".into());
        mine.cells[3][0].text = "not a number, and not written".into();
        s.compare.entries.push(mine);
        // And one the project had becomes this machine's.
        s.compare.entries[1].shared = false;
        let was = config.text();
        s.apply(&mut config, &mut local).unwrap();
        assert!(!config.text().contains("my build") && !config.text().contains("other build") && config.text().contains("name = \"decomp\""), "{}", config.text());
        assert_ne!(config.text(), was);
        assert!(local.text().ends_with("[[compare]]\nname = \"other build\"\npath = \"/build/other.so\"\n\n[[compare]]\nname = \"my build\"\npath = \"/build/mine.so\"\nsync = \"state\"\n"), "{}", local.text());
        dj_core::project::check_settings(&config.text(), &local.text()).unwrap();
        // Read back, they are still this machine's alone, and nothing is pending.
        let s = Settings::from_files(&config, &local);
        assert_eq!(s.compare.entries.iter().map(|e| (e.name.as_str(), e.shared)).collect::<Vec<_>>(), [("decomp", true), ("other build", false), ("my build", false)]);
        assert_eq!(s.pending_in(None), Pending::default());

        // Untouched, the files stay as they were.
        let (mut c2, mut l2) = (TomlFile::parse(Path::new("c"), &before.0).unwrap(), TomlFile::parse(Path::new("l"), &before.1).unwrap());
        Settings::from_files(&c2, &l2).apply(&mut c2, &mut l2).unwrap();
        assert_eq!((c2.text(), l2.text()), before);
    }

    #[test]
    fn core_options() {
        let text = CONFIG.replace("page_kb = \"whole\"\n", "") + "\n[core.options]\n# Zeroed, so power-on is the same every time.\nmesen_ramstate = \"All 0s\"\nmesen_old = \"1\"\n";
        let mut config = TomlFile::parse(Path::new("config.toml"), &text).unwrap();
        let mut local = TomlFile::parse(Path::new("local.toml"), LOCAL).unwrap();
        let mut s = Settings::from_files(&config, &local);
        // Without the core: the options the files set, as text.
        assert_eq!(s.options.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["mesen_old", "mesen_ramstate"]);
        assert!(!s.core_known && s.options[1].kind() == Kind::Text && s.options[1].cells[0].text == "All 0s");

        let values = |v: &[&str]| (v[0].to_string(), v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let core: CoreOptions = [("mesen_ramstate".to_string(), values(&["All 0s", "All 1s", "Random"])), ("mesen_region".to_string(), values(&["Auto", "NTSC", "PAL"]))].into();
        s.set_core_options(&core);
        assert_eq!(s.pending_in(None), Pending::default());
        // The core's options join the files', and those it gave values for are menus.
        assert_eq!(s.options.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["mesen_old", "mesen_ramstate", "mesen_region"]);
        let ram = &s.options[1];
        assert_eq!((ram.kind() == Kind::Choice(&[]), ram.cells[0].value.clone(), ram.cells[0].comment.as_str()), (true, Some("All 0s".into()), "Zeroed, so power-on is the same every time."));
        assert!(s.options[0].default.is_none() && s.options[2].cells[0].orig.is_none());

        s.options[2].cells[0].value = Some("PAL".into());
        s.options[1].cells[1].value = Some("Random".into());
        s.options[0].cells[0].text.clear();
        let p = s.pending_in(None);
        assert_eq!((p.changes, p.locked), (3, 3));
        assert_eq!(s.pending_in(Some(OPTIONS)).changes, 3);
        s.apply(&mut config, &mut local).unwrap();
        assert!(config.text().ends_with("[core.options]\n# Zeroed, so power-on is the same every time.\nmesen_ramstate = \"All 0s\"\nmesen_region = \"PAL\"\n"), "{}", config.text());
        assert!(local.text().ends_with("[core.options]\nmesen_ramstate = \"Random\"\n"), "{}", local.text());
        dj_core::project::check_settings(&config.text(), &local.text()).unwrap();
    }

    #[test]
    fn a_change_that_breaks_the_project_isnt_written() {
        let tmp = std::env::temp_dir().join(format!("dj-gui-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".local")).unwrap();
        std::fs::write(tmp.join("config.toml"), CONFIG.replace("page_kb = \"whole\"\n", "")).unwrap();
        std::fs::write(tmp.join(".local/local.toml"), LOCAL).unwrap();
        let mut s = Settings::load(&tmp).unwrap();
        // The project needs a name.
        s.cells[row(&["name"])][0].text.clear();
        s.cells[row(&["rom", "file"])][0].text = "other.nes".into();
        assert!(s.save(&tmp).is_err());
        assert!(std::fs::read_to_string(tmp.join("config.toml")).unwrap().contains("game.nes"));

        s.cells[row(&["name"])][0].text = "Other".into();
        s.save(&tmp).unwrap();
        let text = std::fs::read_to_string(tmp.join("config.toml")).unwrap();
        assert!(text.contains("name = \"Other\"") && text.contains("file = \"other.nes\"") && text.contains("# The title, as on the box."), "{text}");
        assert_eq!(std::fs::read_to_string(tmp.join(".local/local.toml")).unwrap(), LOCAL);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
