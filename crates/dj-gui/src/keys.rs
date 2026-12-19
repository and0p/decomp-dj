//! Every key the GUI acts on, in one place (docs/gui.md#keyboard): the keys that play the
//! recorded controller's inputs, the two recording keys, and the shortcuts for the GUI's
//! own actions. `Keymap` is the whole set, saved in `[keyboard]` in local.toml.
//! `App::shortcuts` reads the keyboard once a frame through `pressed`, and a key cell
//! waiting for a press (`KeymapEditor::capture`) takes the key before anything else sees it.
//!
//! Escape and Enter in a dialog (close it, confirm a field) aren't actions: they are what
//! every dialog does, and are handled where the dialog is drawn.

use crate::record::{button_name, control_id, control_key, BUTTONS, STICKS};
use crate::strings as t;
use dj_core::controls::{control_from_name, Controls};
use dj_core::format::{direction_of, InputKey, DEVICE_JOYPAD};
use dj_core::project::KeyboardLocal;
use egui::{Key, KeyboardShortcut, Modifiers};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Something the GUI does from the keyboard.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Action {
    PlayPause,
    StepForward,
    StepBack,
    Slower,
    Faster,
    GoToStart,
    GoToEnd,
    AddEvent,
    AddWrite,
    TrimToPlayhead,
    Rename,
    Save,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    DeletePresses,
    ClearSelection,
    MovePressesUp,
    MovePressesDown,
    StopRecording,
}

/// When an action's shortcut is live.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    /// Recording or not.
    Always,
    /// Only while recording isn't on: the keys are the game's then.
    NotRecording,
    /// Only while recording.
    Recording,
}

impl Action {
    /// In the order the Shortcuts page lists them.
    pub const ALL: [Action; 23] = [
        Action::PlayPause,
        Action::StepForward,
        Action::StepBack,
        Action::Slower,
        Action::Faster,
        Action::GoToStart,
        Action::GoToEnd,
        Action::Save,
        Action::Undo,
        Action::Redo,
        Action::Cut,
        Action::Copy,
        Action::Paste,
        Action::SelectAll,
        Action::AddEvent,
        Action::AddWrite,
        Action::TrimToPlayhead,
        Action::Rename,
        Action::DeletePresses,
        Action::ClearSelection,
        Action::MovePressesUp,
        Action::MovePressesDown,
        Action::StopRecording,
    ];

    /// Its key in `[keyboard.shortcuts]`.
    pub fn name(self) -> &'static str {
        match self {
            Action::PlayPause => "play_pause",
            Action::StepForward => "step_forward",
            Action::StepBack => "step_back",
            Action::Slower => "slower",
            Action::Faster => "faster",
            Action::GoToStart => "go_to_start",
            Action::GoToEnd => "go_to_end",
            Action::AddEvent => "add_event",
            Action::AddWrite => "add_write",
            Action::TrimToPlayhead => "trim_to_playhead",
            Action::Rename => "rename",
            Action::Save => "save",
            Action::Undo => "undo",
            Action::Redo => "redo",
            Action::Cut => "cut",
            Action::Copy => "copy",
            Action::Paste => "paste",
            Action::SelectAll => "select_all",
            Action::DeletePresses => "delete_presses",
            Action::ClearSelection => "clear_selection",
            Action::MovePressesUp => "move_presses_up",
            Action::MovePressesDown => "move_presses_down",
            Action::StopRecording => "stop_recording",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.name() == name)
    }

    /// What the Shortcuts page calls it.
    pub fn label(self) -> &'static str {
        match self {
            Action::PlayPause => t::KEY_PLAY_PAUSE,
            Action::StepForward => t::KEY_STEP_FORWARD,
            Action::StepBack => t::KEY_STEP_BACK,
            Action::Slower => t::KEY_SLOWER,
            Action::Faster => t::KEY_FASTER,
            Action::GoToStart => t::KEY_GO_TO_START,
            Action::GoToEnd => t::KEY_GO_TO_END,
            Action::AddEvent => t::KEY_ADD_EVENT,
            Action::AddWrite => t::KEY_ADD_WRITE,
            Action::TrimToPlayhead => t::KEY_TRIM_TO_PLAYHEAD,
            Action::Rename => t::KEY_RENAME,
            Action::Save => t::KEY_SAVE,
            Action::Undo => t::KEY_UNDO,
            Action::Redo => t::KEY_REDO,
            Action::Cut => t::KEY_CUT,
            Action::Copy => t::KEY_COPY,
            Action::Paste => t::KEY_PASTE,
            Action::SelectAll => t::KEY_SELECT_ALL,
            Action::DeletePresses => t::KEY_DELETE_PRESSES,
            Action::ClearSelection => t::KEY_CLEAR_SELECTION,
            Action::MovePressesUp => t::KEY_MOVE_PRESSES_UP,
            Action::MovePressesDown => t::KEY_MOVE_PRESSES_DOWN,
            Action::StopRecording => t::KEY_STOP_RECORDING,
        }
    }

    pub fn when(self) -> When {
        match self {
            Action::Save | Action::Undo | Action::Redo | Action::Cut | Action::Copy | Action::Paste | Action::SelectAll => When::Always,
            // Playing, stepping (which writes nothing) and the speed go on while recording:
            // after a rewind, the next move is one of them.
            Action::PlayPause | Action::StepForward | Action::StepBack | Action::Slower | Action::Faster => When::Always,
            Action::StopRecording => When::Recording,
            _ => When::NotRecording,
        }
    }

    /// Whether holding its key repeats it (stepping, moving presses, undo). Others act once
    /// per press: a held Space mustn't flick between play and pause.
    pub fn repeats(self) -> bool {
        matches!(self, Action::StepForward | Action::StepBack | Action::MovePressesUp | Action::MovePressesDown | Action::Undo | Action::Redo)
    }

    /// The piano roll's own actions: they act on its selection, and are live only with one.
    pub fn is_roll(self) -> bool {
        matches!(self, Action::DeletePresses | Action::ClearSelection | Action::MovePressesUp | Action::MovePressesDown)
    }

    /// The shortcuts dj starts with.
    pub fn defaults(self) -> Vec<KeyboardShortcut> {
        let k = |m: Modifiers, key: Key| KeyboardShortcut::new(m, key);
        let (none, cmd, alt) = (Modifiers::NONE, Modifiers::COMMAND, Modifiers::ALT);
        match self {
            Action::PlayPause => vec![k(none, Key::Space)],
            Action::StepForward => vec![k(none, Key::ArrowRight)],
            Action::StepBack => vec![k(none, Key::ArrowLeft)],
            // The transport's − and +. Plus is where a layout has it unshifted.
            Action::Slower => vec![k(none, Key::Minus)],
            Action::Faster => vec![k(none, Key::Equals), k(none, Key::Plus)],
            Action::GoToStart => vec![k(none, Key::Home)],
            Action::GoToEnd => vec![k(none, Key::End)],
            Action::AddEvent => vec![k(none, Key::E)],
            Action::AddWrite => vec![],
            Action::TrimToPlayhead => vec![],
            Action::Rename => vec![k(none, Key::Enter), k(none, Key::F2)],
            Action::Save => vec![k(cmd, Key::S)],
            Action::Undo => vec![k(cmd, Key::Z)],
            Action::Redo => vec![k(cmd | Modifiers::SHIFT, Key::Z), k(cmd, Key::Y)],
            Action::Cut => vec![k(cmd, Key::X)],
            Action::Copy => vec![k(cmd, Key::C)],
            Action::Paste => vec![k(cmd, Key::V)],
            Action::SelectAll => vec![k(cmd, Key::A)],
            Action::DeletePresses => vec![k(none, Key::Delete), k(none, Key::Backspace)],
            Action::ClearSelection => vec![k(none, Key::Escape)],
            Action::MovePressesUp => vec![k(alt, Key::ArrowUp)],
            Action::MovePressesDown => vec![k(alt, Key::ArrowDown)],
            Action::StopRecording => vec![k(none, Key::Escape)],
        }
    }

    /// The clipboard event some platforms send in place of this action's default key.
    fn clipboard_event(self, e: &egui::Event) -> bool {
        matches!((self, e), (Action::Cut, egui::Event::Cut) | (Action::Copy, egui::Event::Copy) | (Action::Paste, egui::Event::Paste(_)))
    }
}

/// The modifiers a shortcut is kept with: Ctrl/Cmd (whichever is the platform's command
/// key), Alt and Shift.
fn plain_modifiers(m: Modifiers) -> Modifiers {
    Modifiers { alt: m.alt, shift: m.shift, command: m.command, ctrl: false, mac_cmd: false }
}

/// A shortcut as `[keyboard.shortcuts]` spells it: `Cmd+Shift+Z`, `E`, `Alt+Up`. Cmd
/// is Ctrl on Windows and Linux.
pub fn shortcut_name(s: &KeyboardShortcut) -> String {
    let m = s.modifiers;
    let mut out = String::new();
    for (on, name) in [(m.command, "Cmd"), (m.alt, "Alt"), (m.shift, "Shift")] {
        if on {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(s.logical_key.name());
    out
}

pub fn parse_shortcut(text: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut m = Modifiers::NONE;
    for p in parts {
        match p.to_ascii_lowercase().as_str() {
            "cmd" | "ctrl" | "command" => m.command = true,
            "alt" | "option" => m.alt = true,
            "shift" => m.shift = true,
            _ => return None,
        }
    }
    Some(KeyboardShortcut::new(m, key))
}

/// Every key the GUI acts on: the controller being recorded, the two recording keys and
/// the shortcuts.
#[derive(Clone, PartialEq, Debug)]
pub struct Keymap {
    /// Control to key: a joypad button id, or a stick direction (`STICKS`).
    pub buttons: BTreeMap<u32, Key>,
    /// Recording: writes the held buttons to the next frame and steps to it.
    pub commit: Option<Key>,
    /// Recording: steps back a frame.
    pub rewind: Option<Key>,
    /// Every action's shortcuts (none: it has no key).
    pub shortcuts: BTreeMap<Action, Vec<KeyboardShortcut>>,
}

impl Default for Keymap {
    /// WASD for the d-pad, J = B, K = A, U = Select, I = Start; Enter commits and
    /// Backspace rewinds; each action's own shortcuts. (Per-console defaults are on the
    /// roadmap.)
    fn default() -> Self {
        let buttons = [(4, Key::W), (5, Key::S), (6, Key::A), (7, Key::D), (0, Key::J), (8, Key::K), (2, Key::U), (3, Key::I)].into_iter().collect();
        Keymap { buttons, commit: Some(Key::Enter), rewind: Some(Key::Backspace), shortcuts: default_shortcuts() }
    }
}

fn default_shortcuts() -> BTreeMap<Action, Vec<KeyboardShortcut>> {
    Action::ALL.into_iter().map(|a| (a, a.defaults())).collect()
}

/// A bindable control by its name in `[keyboard]` and `[[ports]]` (`B`, `L2`, `RIGHT Y-`).
fn button_id(name: &str) -> Option<u32> {
    control_from_name(0, name).and_then(control_id)
}

impl Keymap {
    /// From `[keyboard]` in local.toml; the defaults when there is none. An action the
    /// table doesn't list keeps its defaults.
    pub fn from_local(k: Option<&KeyboardLocal>) -> Keymap {
        let d = Keymap::default();
        let Some(k) = k else { return d };
        let key = |v: &Option<String>, def: Option<Key>| match v {
            Some(s) if s.is_empty() => None,
            Some(s) => Key::from_name(s).or(def),
            None => def,
        };
        // Buttons: once written, the table is the whole set. With none written (only
        // shortcuts set), the default buttons.
        let buttons = if k.buttons.is_empty() && k.commit.is_none() && k.rewind.is_none() { d.buttons } else { k.buttons.iter().filter_map(|(b, key)| Some((button_id(b)?, Key::from_name(key)?))).collect() };
        let mut shortcuts = d.shortcuts;
        for (name, list) in &k.shortcuts {
            if let Some(a) = Action::from_name(name) {
                shortcuts.insert(a, list.iter().filter_map(|s| parse_shortcut(s)).collect());
            }
        }
        let rewind = key(&k.rewind, d.rewind);
        let mut commit = key(&k.commit, d.commit);
        // Commit once shared Play / pause's key, an option choosing which of the two it was.
        // Both are live while recording now, so a commit read on that key (a file from
        // then) takes dj's own, if no other game key has it.
        if commit.is_some_and(|c| plain_key(&shortcuts, Action::PlayPause, c)) {
            commit = d.commit.filter(|c| rewind != Some(*c) && !buttons.values().any(|b| b == c) && !plain_key(&shortcuts, Action::PlayPause, *c));
        }
        Keymap { buttons, commit, rewind, shortcuts }
    }

    /// `[keyboard]`: every button key, and the shortcuts that aren't dj's own.
    pub fn to_local(&self) -> KeyboardLocal {
        KeyboardLocal {
            buttons: self.buttons.iter().map(|(b, k)| (button_name(*b), k.name().to_string())).collect(),
            commit: Some(self.commit.map(|k| k.name().to_string()).unwrap_or_default()),
            rewind: Some(self.rewind.map(|k| k.name().to_string()).unwrap_or_default()),
            shortcuts: self.shortcuts.iter().filter(|(a, s)| **s != a.defaults()).map(|(a, s)| (a.name().to_string(), s.iter().map(shortcut_name).collect())).collect(),
        }
    }

    /// The keys that play the game while recording: the buttons, commit and rewind.
    pub fn game_eq(&self, other: &Keymap) -> bool {
        (&self.buttons, self.commit, self.rewind) == (&other.buttons, other.commit, other.rewind)
    }

    /// Puts the game's keys back to dj's, leaving the shortcuts.
    pub fn default_game(&mut self) {
        let d = Keymap::default();
        (self.buttons, self.commit, self.rewind) = (d.buttons, d.commit, d.rewind);
    }

    pub fn default_shortcuts(&mut self) {
        self.shortcuts = default_shortcuts();
    }

    /// The buttons and stick directions of controller `port` whose keys are held.
    pub fn chord(&self, held: &HashSet<Key>, port: u32) -> Vec<InputKey> {
        self.buttons.iter().filter(|(_, k)| held.contains(k)).map(|(b, _)| control_key(*b, port)).collect()
    }

    /// The stick axes (stick, axis) that have a key on either direction: recording treats
    /// those as buttons.
    pub fn stick_axes(&self) -> BTreeSet<(u32, u32)> {
        self.buttons.keys().filter_map(|b| direction_of(control_key(*b, 0))).map(|(a, _)| (a.index, a.id)).collect()
    }

    /// True when `k` plays the game while recording: a button's key, commit or rewind.
    pub fn plays(&self, k: Key) -> bool {
        self.buttons.values().any(|b| *b == k) || self.rewind == Some(k) || self.commit == Some(k)
    }

    /// The keys that play and pause while recording: Play / pause's own without Ctrl/Cmd or
    /// Alt, unless they play the game. Holding one plays until it is let go
    /// (`App::record_keys`).
    pub fn play_keys(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = self.shortcuts.get(&Action::PlayPause).into_iter().flatten().filter(|s| is_plain(s)).map(|s| s.logical_key).filter(|k| !self.plays(*k)).collect();
        keys.dedup();
        keys
    }

    /// The action's first shortcut, as the platform shows it (for menus); empty for none.
    pub fn shortcut_text(&self, ctx: &egui::Context, a: Action) -> String {
        self.shortcuts.get(&a).and_then(|s| s.first()).map(|s| ctx.format_shortcut(s)).unwrap_or_default()
    }

    /// A tooltip: `label` and the action's first shortcut, if it has one ("Step back (⏴)").
    pub fn tip(&self, ctx: &egui::Context, label: &str, a: Action) -> String {
        match self.shortcut_text(ctx, a) {
            s if s.is_empty() => label.to_string(),
            s => format!("{label} ({s})"),
        }
    }

    /// A shortcut of an action live while recording that recording takes for the game
    /// instead (a key without Ctrl/Cmd or Alt that plays an input).
    pub fn shadowed(&self, a: Action, s: &KeyboardShortcut) -> bool {
        a.when() != When::NotRecording && is_plain(s) && self.plays(s.logical_key)
    }
}

/// Whether `a` has a shortcut on `k` without Ctrl/Cmd or Alt.
fn plain_key(shortcuts: &BTreeMap<Action, Vec<KeyboardShortcut>>, a: Action, k: Key) -> bool {
    shortcuts.get(&a).is_some_and(|l| l.iter().any(|s| is_plain(s) && s.logical_key == k))
}

/// Without Ctrl/Cmd or Alt: a key recording can take for the game.
fn is_plain(s: &KeyboardShortcut) -> bool {
    !s.modifiers.command && !s.modifiers.ctrl && !s.modifiers.mac_cmd && !s.modifiers.alt
}

/// What the keyboard is for this frame.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub recording: bool,
}

impl Mode {
    fn live(self, w: When) -> bool {
        match w {
            When::Always => true,
            When::NotRecording => !self.recording,
            When::Recording => self.recording,
        }
    }
}

/// The actions whose shortcuts were pressed this frame, their keys taken from the input so
/// nothing else acts on them. An action is live by its `When` in `mode` and `available`;
/// while recording, a key that plays the game is the game's, unless Ctrl/Cmd or Alt is held.
/// Shortcuts with more modifiers are tried first, so Cmd+Shift+Z isn't taken as Cmd+Z.
pub fn pressed(i: &mut egui::InputState, map: &Keymap, mode: Mode, available: impl Fn(Action) -> bool) -> BTreeSet<Action> {
    let live: Vec<Action> = Action::ALL.into_iter().filter(|a| mode.live(a.when()) && available(*a)).collect();
    let mut tries: Vec<(Action, KeyboardShortcut)> = live
        .iter()
        .flat_map(|a| map.shortcuts.get(a).into_iter().flatten().map(move |s| (*a, *s)))
        .filter(|(_, s)| !(mode.recording && is_plain(s) && map.plays(s.logical_key)))
        .collect();
    let weight = |m: Modifiers| m.command as u8 + m.alt as u8 + m.shift as u8;
    tries.sort_by_key(|(_, s)| std::cmp::Reverse(weight(s.modifiers)));
    let mut out = BTreeSet::new();
    for (a, s) in tries {
        // Every press of the key is taken, so nothing else acts on it; a held key's repeats
        // only count for an action that repeats.
        let mut fire = false;
        i.events.retain(|e| match e {
            egui::Event::Key { key, pressed: true, repeat, modifiers, .. } if *key == s.logical_key && modifiers.matches_logically(s.modifiers) => {
                fire |= !*repeat || a.repeats();
                false
            }
            _ => true,
        });
        if fire {
            out.insert(a);
        }
    }
    // Some platforms send Cut, Copy and Paste for their keys instead of the key presses:
    // they count while the action still has its default shortcut.
    for a in live.into_iter().filter(|a| matches!(a, Action::Cut | Action::Copy | Action::Paste)) {
        if map.shortcuts.get(&a).is_some_and(|s| s.contains(&a.defaults()[0])) {
            let before = i.events.len();
            i.events.retain(|e| !a.clipboard_event(e));
            if i.events.len() != before {
                out.insert(a);
            }
        }
    }
    out
}

/// A key cell: an input of the controller being recorded, a recording key, or one of an
/// action's shortcuts (by its place in the list; the list's length is a new one).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    Button(u32),
    Commit,
    Rewind,
    Shortcut(Action, usize),
}

/// Edits a copy of a keymap: the settings' Controllers and Shortcuts pages, and File >
/// Keyboard mapping… with no project open.
pub struct KeymapEditor {
    pub draft: Keymap,
    /// The cell waiting for a key press.
    pub waiting: Option<Slot>,
}

pub enum MappingResult {
    Save(Keymap),
    Cancel,
}

impl KeymapEditor {
    pub fn new(k: &Keymap) -> Self {
        KeymapEditor { draft: k.clone(), waiting: None }
    }

    /// A game key's cell: its key.
    pub fn key(&self, s: Slot) -> Option<Key> {
        match s {
            Slot::Button(b) => self.draft.buttons.get(&b).copied(),
            Slot::Commit => self.draft.commit,
            Slot::Rewind => self.draft.rewind,
            Slot::Shortcut(..) => None,
        }
    }

    /// What a cell shows: its key or shortcut, as the platform names it.
    pub fn text(&self, ctx: &egui::Context, s: Slot) -> Option<String> {
        match s {
            Slot::Shortcut(a, n) => self.draft.shortcuts.get(&a).and_then(|l| l.get(n)).map(|s| ctx.format_shortcut(s)),
            _ => self.key(s).map(|k| k.name().to_string()),
        }
    }

    /// Puts what was pressed on `slot` (None: takes its key off). A game key leaves any
    /// other game cell that had it; a shortcut leaves any other action that had it. A key
    /// can be both a game key and a shortcut: recording takes it for the game.
    pub fn assign(&mut self, slot: Slot, pressed: Option<(Key, Modifiers)>) {
        let d = &mut self.draft;
        match slot {
            Slot::Shortcut(a, n) => {
                let new = pressed.map(|(k, m)| KeyboardShortcut::new(plain_modifiers(m), k));
                if let Some(s) = new {
                    for list in d.shortcuts.values_mut() {
                        list.retain(|x| *x != s);
                    }
                    // Play / pause and Commit are both live while recording: one key can't
                    // be both, so it leaves Commit.
                    if a == Action::PlayPause && is_plain(&s) && d.commit == Some(s.logical_key) {
                        d.commit = None;
                    }
                }
                let list = d.shortcuts.entry(a).or_default();
                match new {
                    Some(s) if n < list.len() => list[n] = s,
                    Some(s) => list.push(s),
                    None if n < list.len() => {
                        list.remove(n);
                    }
                    None => {}
                }
            }
            _ => {
                let key = pressed.map(|(k, _)| k);
                if let Some(k) = key {
                    d.buttons.retain(|_, v| *v != k);
                    if d.commit == Some(k) {
                        d.commit = None;
                    }
                    if d.rewind == Some(k) {
                        d.rewind = None;
                    }
                    // ... and Play / pause's key given to Commit leaves Play / pause.
                    if slot == Slot::Commit {
                        if let Some(list) = d.shortcuts.get_mut(&Action::PlayPause) {
                            list.retain(|s| !(is_plain(s) && s.logical_key == k));
                        }
                    }
                }
                match (slot, key) {
                    (Slot::Button(b), Some(k)) => {
                        d.buttons.insert(b, k);
                    }
                    (Slot::Button(b), None) => {
                        d.buttons.remove(&b);
                    }
                    (Slot::Commit, k) => d.commit = k,
                    (Slot::Rewind, k) => d.rewind = k,
                    (Slot::Shortcut(..), _) => unreachable!(),
                }
            }
        }
    }

    /// While a cell waits, the keyboard is its alone: the first key pressed goes to it
    /// (Escape stops the wait and binds nothing), and every other key event, typed text and
    /// clipboard event this frame is dropped, so no shortcut, field or dialog acts on them.
    /// Call before anything else reads the frame's input.
    pub fn capture(&mut self, ctx: &egui::Context) {
        let Some(slot) = self.waiting else { return };
        let got = ctx.input_mut(|i| {
            let mut got = None;
            i.events.retain(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } if got.is_none() => {
                    got = Some((*key, *modifiers));
                    false
                }
                egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Cut | egui::Event::Copy | egui::Event::Paste(_) => false,
                _ => true,
            });
            got
        });
        match got {
            Some((Key::Escape, _)) => self.waiting = None,
            Some(p) => {
                self.assign(slot, Some(p));
                self.waiting = None;
            }
            None => {}
        }
    }

    /// File > Keyboard mapping… with no project open: the keys of the controller being
    /// recorded, by what `controls` calls them on `port`.
    pub fn show(&mut self, ctx: &egui::Context, controls: &Controls, port: u32) -> Option<MappingResult> {
        let mut out = None;
        let mut open = true;
        egui::Window::new(t::KEYBOARD_MAPPING_TITLE).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(egui::RichText::new(t::KEYS_FOR_THE_CONTROLLER_BEING).weak());
            ui.add_space(4.0);
            let mut slots = game_slots(self, controls, port);
            slots.push((t::COMMIT_ONE_FRAME.into(), Slot::Commit));
            slots.push((t::REWIND_ONE_FRAME.into(), Slot::Rewind));
            egui::Grid::new("key_map").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                for (label, slot) in slots {
                    ui.label(label);
                    ui.horizontal(|ui| key_cell(ui, self, slot));
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(t::RESET_TO_DEFAULT).clicked() {
                    self.draft.default_game();
                    self.waiting = None;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t::SAVE_TITLE).clicked() {
                        out = Some(MappingResult::Save(self.draft.clone()));
                    }
                    if ui.button(t::CANCEL).clicked() {
                        out = Some(MappingResult::Cancel);
                    }
                });
            });
        });
        if !open {
            out = Some(MappingResult::Cancel);
        }
        out
    }
}

/// The game-key cells of the controller on `port`: the buttons the core or the project
/// names (all of them for a core that names none; a button with a key shows whatever
/// else), then the directions of its sticks, each with what it is called.
fn game_slots(ed: &KeymapEditor, controls: &Controls, port: u32) -> Vec<(String, Slot)> {
    let mut slots: Vec<(String, Slot)> = BUTTONS
        .iter()
        .filter_map(|b| {
            let key = InputKey { port, device: DEVICE_JOYPAD, index: 0, id: *b };
            let shown = ed.key(Slot::Button(*b)).is_some() || controls.has(key) || (!controls.core_knows(port) && !controls.hidden(key));
            let name = match controls.label(key) {
                Some(l) if l != button_name(*b) => format!("{l} ({})", button_name(*b)),
                _ => button_name(*b),
            };
            shown.then_some((name, Slot::Button(*b)))
        })
        .collect();
    for b in STICKS {
        let key = control_key(b, port);
        let Some((axis, positive)) = direction_of(key) else { continue };
        if ed.key(Slot::Button(b)).is_none() && !controls.has(axis) && !controls.directions(axis) {
            continue;
        }
        let way = match (axis.id, positive) {
            (0, false) => t::STICK_LEFT,
            (0, true) => t::STICK_RIGHT,
            (_, false) => t::STICK_UP,
            (_, true) => t::STICK_DOWN,
        };
        let name = match (controls.label(key), controls.label(axis)) {
            // The project's own name for the direction (a C button), else the stick's and which way.
            (Some(l), _) => format!("{l} ({})", button_name(b)),
            (None, Some(a)) => format!("{a} {way} ({})", button_name(b)),
            (None, None) => format!("{} {way}", button_name(b)),
        };
        slots.push((name, Slot::Button(b)));
    }
    slots
}

/// A key cell: click it, then press the key (Escape cancels). The small button beside it
/// takes the key off.
pub fn key_cell(ui: &mut egui::Ui, ed: &mut KeymapEditor, slot: Slot) {
    let waiting = ed.waiting == Some(slot);
    let now = ed.text(ui.ctx(), slot);
    let text = match (waiting, &now) {
        (true, _) => egui::RichText::new(t::PRESS_A_KEY),
        (false, Some(k)) => egui::RichText::new(k),
        (false, None) => egui::RichText::new(t::SET_KEY_NONE).weak(),
    };
    if ui.add(egui::Button::new(text).min_size(egui::vec2(96.0, 0.0)).selected(waiting)).on_hover_text(t::SET_KEY_TIP).clicked() {
        ed.waiting = (!waiting).then_some(slot);
    }
    if ui.add_enabled(now.is_some(), egui::Button::new("x").small()).on_hover_text(t::NO_KEY_TIP).clicked() {
        ed.assign(slot, None);
        ed.waiting = None;
    }
}

/// The Shortcuts page: a row per action with its shortcuts, a cell to add one, and the way
/// back to dj's own.
pub fn shortcuts_ui(ui: &mut egui::Ui, ed: &mut KeymapEditor, query: &str) {
    ui.label(egui::RichText::new(t::SET_SHORTCUTS_ABOUT).weak().small());
    ui.add_space(4.0);
    egui::Grid::new("shortcuts").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
        for a in Action::ALL.into_iter().filter(|a| query.is_empty() || shortcut_matches(*a, query)) {
            let tip = match a.when() {
                When::Always => t::KEY_WHEN_ALWAYS,
                When::NotRecording => t::KEY_WHEN_NOT_RECORDING,
                When::Recording => t::KEY_WHEN_RECORDING,
            };
            ui.label(a.label()).on_hover_text(tip);
            ui.horizontal(|ui| {
                let list = ed.draft.shortcuts.get(&a).cloned().unwrap_or_default();
                for (n, s) in list.iter().enumerate() {
                    key_cell(ui, ed, Slot::Shortcut(a, n));
                    if ed.draft.shadowed(a, s) {
                        ui.label(egui::RichText::new("!").color(ui.visuals().warn_fg_color)).on_hover_text(t::KEY_SHADOWED_TIP);
                    }
                }
                let add = Slot::Shortcut(a, list.len());
                let waiting = ed.waiting == Some(add);
                if ui.add(egui::Button::new(if waiting { t::PRESS_A_KEY } else { "+" }).selected(waiting)).on_hover_text(t::KEY_ADD_SHORTCUT_TIP).clicked() {
                    ed.waiting = (!waiting).then_some(add);
                }
            });
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    if ui.add_enabled(ed.draft.shortcuts != default_shortcuts(), egui::Button::new(t::SET_DEFAULT_SHORTCUTS)).on_hover_text(t::SET_DEFAULT_SHORTCUTS_TIP).clicked() {
        ed.draft.default_shortcuts();
        ed.waiting = None;
    }
}

/// Whether the settings' search finds the action.
pub fn shortcut_matches(a: Action, query: &str) -> bool {
    a.label().to_lowercase().contains(query) || a.name().contains(query)
}

/// Whether the search finds anything on the Shortcuts page.
pub fn any_shortcut_matches(query: &str) -> bool {
    Action::ALL.into_iter().any(|a| shortcut_matches(a, query))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(m: Modifiers, k: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(m, k)
    }

    #[test]
    fn keymap_round_trip() {
        let k = Keymap::default();
        assert_eq!(Keymap::from_local(Some(&k.to_local())), k);
        // Only shortcuts that aren't dj's own are written.
        assert!(k.to_local().shortcuts.is_empty());
        let mut none = k.clone();
        none.commit = None;
        none.shortcuts.insert(Action::AddEvent, vec![sc(Modifiers::SHIFT, Key::E)]);
        none.shortcuts.insert(Action::Rename, vec![]);
        let local = none.to_local();
        assert_eq!(local.shortcuts.get("add_event"), Some(&vec!["Shift+E".to_string()]));
        assert_eq!(local.shortcuts.get("rename"), Some(&vec![]));
        assert_eq!(Keymap::from_local(Some(&local)), none);
        let held: HashSet<Key> = [Key::W, Key::K, Key::Q].into_iter().collect();
        let mut c = k.chord(&held, 1);
        c.sort();
        let pad = |id| InputKey { port: 1, device: DEVICE_JOYPAD, index: 0, id };
        assert_eq!(c, vec![pad(4), pad(8)]);
    }

    #[test]
    fn only_shortcuts_keep_the_default_buttons() {
        let local = KeyboardLocal { shortcuts: [("save".to_string(), vec!["F5".to_string()])].into_iter().collect(), ..Default::default() };
        let k = Keymap::from_local(Some(&local));
        assert!(k.game_eq(&Keymap::default()));
        assert_eq!(k.shortcuts[&Action::Save], vec![sc(Modifiers::NONE, Key::F5)]);
    }

    #[test]
    fn stick_directions_have_names_and_keys() {
        // Every bindable control has a name that reads back as itself.
        for id in BUTTONS.into_iter().chain(STICKS) {
            assert_eq!(button_id(&button_name(id)), Some(id), "{}", button_name(id));
        }
        assert_eq!(button_name(16), "LEFT X-");
        assert_eq!(button_name(23), "RIGHT Y+");
        // [keyboard] round trip, and the chord on another controller.
        let mut b = Keymap::default();
        b.buttons.insert(button_id("RIGHT Y-").unwrap(), Key::ArrowUp);
        let back = Keymap::from_local(Some(&b.to_local()));
        assert_eq!(back, b);
        assert_eq!(b.stick_axes(), [(1, 1)].into_iter().collect());
        let chord = b.chord(&[Key::ArrowUp].into_iter().collect(), 2);
        assert_eq!(chord, vec![control_key(22, 2)]);
        assert_eq!(dj_core::format::input_text(chord[0], 1), "P3 ANALOG RIGHT Y -32767");
    }

    #[test]
    fn shortcut_names() {
        for s in ["Cmd+Shift+Z", "E", "Alt+Up", "Cmd+Plus"] {
            assert_eq!(shortcut_name(&parse_shortcut(s).unwrap()), s);
        }
        assert_eq!(parse_shortcut("ctrl+s"), Some(sc(Modifiers::COMMAND, Key::S)));
        assert_eq!(parse_shortcut("Alt+ArrowUp"), Some(sc(Modifiers::ALT, Key::ArrowUp)));
        assert_eq!(parse_shortcut("Hyper+S"), None);
        assert_eq!(parse_shortcut("Cmd+"), None);
    }

    #[test]
    fn assigning_moves_a_key() {
        let mut ed = KeymapEditor::new(&Keymap::default());
        // E on Undo leaves Add event without a shortcut; a game key may still be E.
        ed.assign(Slot::Button(9), Some((Key::E, Modifiers::NONE)));
        ed.assign(Slot::Shortcut(Action::Undo, 1), Some((Key::E, Modifiers::NONE)));
        assert_eq!(ed.draft.shortcuts[&Action::AddEvent], vec![]);
        assert_eq!(ed.draft.shortcuts[&Action::Undo], vec![sc(Modifiers::COMMAND, Key::Z), sc(Modifiers::NONE, Key::E)]);
        assert_eq!(ed.key(Slot::Button(9)), Some(Key::E));
        // Undo is live while recording, and E plays X then: recording takes it.
        assert!(ed.draft.shadowed(Action::Undo, &sc(Modifiers::NONE, Key::E)));
        assert!(!ed.draft.shadowed(Action::Undo, &sc(Modifiers::COMMAND, Key::Z)));
        ed.assign(Slot::Shortcut(Action::Undo, 0), None);
        assert_eq!(ed.draft.shortcuts[&Action::Undo], vec![sc(Modifiers::NONE, Key::E)]);
        // A game key leaves the other game cells, not the shortcuts.
        ed.assign(Slot::Commit, Some((Key::E, Modifiers::SHIFT)));
        assert_eq!((ed.key(Slot::Button(9)), ed.draft.commit), (None, Some(Key::E)));
        assert_eq!(ed.draft.shortcuts[&Action::Undo], vec![sc(Modifiers::NONE, Key::E)]);
    }

    /// Play / pause and Commit are both live while recording, so they never share a key.
    #[test]
    fn commit_and_play_pause_keep_apart() {
        // Whichever is given the key last has it.
        let mut ed = KeymapEditor::new(&Keymap::default());
        ed.assign(Slot::Commit, Some((Key::Space, Modifiers::NONE)));
        assert_eq!((ed.draft.commit, ed.draft.shortcuts[&Action::PlayPause].clone()), (Some(Key::Space), vec![]));
        ed.assign(Slot::Shortcut(Action::PlayPause, 0), Some((Key::Space, Modifiers::NONE)));
        assert_eq!((ed.draft.commit, ed.draft.shortcuts[&Action::PlayPause].clone()), (None, vec![sc(Modifiers::NONE, Key::Space)]));
        // With Ctrl/Cmd it is another key: recording never takes those.
        ed.assign(Slot::Commit, Some((Key::P, Modifiers::NONE)));
        ed.assign(Slot::Shortcut(Action::PlayPause, 1), Some((Key::P, Modifiers::COMMAND)));
        assert_eq!(ed.draft.commit, Some(Key::P));
        // A file from when Commit was Play / pause's key (Space for both): Commit takes dj's
        // own, unless a button has that one.
        let old = KeyboardLocal { commit: Some("Space".into()), rewind: Some("Backspace".into()), ..Default::default() };
        assert_eq!(Keymap::from_local(Some(&old)).commit, Some(Key::Enter));
        let taken = KeyboardLocal { buttons: [("START".to_string(), "Enter".to_string())].into_iter().collect(), ..old.clone() };
        assert_eq!(Keymap::from_local(Some(&taken)).commit, None);
        // Play / pause on dj's commit key too: no key, rather than one that does both.
        let both = KeyboardLocal { commit: Some("Enter".into()), shortcuts: [("play_pause".to_string(), vec!["Enter".to_string()])].into_iter().collect(), ..old.clone() };
        assert_eq!(Keymap::from_local(Some(&both)).commit, None);
        // Play / pause moved off it: Space is Commit's, as written.
        let moved = KeyboardLocal { shortcuts: [("play_pause".to_string(), vec!["P".to_string()])].into_iter().collect(), ..old };
        assert_eq!(Keymap::from_local(Some(&moved)).commit, Some(Key::Space));
    }

    fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput { events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], ..Default::default() }
    }

    /// Runs a frame of `ctx` with `input`.
    fn frame(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) {
        ctx.run_ui(input, f).textures_delta.clear();
    }

    /// Runs a frame with `input` and returns what `pressed` found.
    fn fired(input: egui::RawInput, map: &Keymap, mode: Mode) -> BTreeSet<Action> {
        let ctx = egui::Context::default();
        let mut out = BTreeSet::new();
        frame(&ctx, input, |ui| {
            out = ui.ctx().input_mut(|i| pressed(i, map, mode, |_| true));
        });
        out
    }

    #[test]
    fn the_right_action_fires() {
        let map = Keymap::default();
        let normal = Mode { recording: false };
        let rec = Mode { recording: true };
        assert_eq!(fired(press(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT), &map, normal), [Action::Redo].into());
        assert_eq!(fired(press(Key::Z, Modifiers::COMMAND), &map, normal), [Action::Undo].into());
        assert_eq!(fired(press(Key::E, Modifiers::NONE), &map, normal), [Action::AddEvent].into());
        // Recording: E is off and Escape stops.
        assert_eq!(fired(press(Key::E, Modifiers::NONE), &map, rec), [].into());
        assert_eq!(fired(press(Key::Escape, Modifiers::NONE), &map, rec), [Action::StopRecording].into());
        assert_eq!(fired(press(Key::Escape, Modifiers::NONE), &map, normal), [Action::ClearSelection].into());
        // Space plays and pauses, recording or not. A key that plays a button is the game's.
        assert_eq!(fired(press(Key::Space, Modifiers::NONE), &map, normal), [Action::PlayPause].into());
        assert_eq!(fired(press(Key::Space, Modifiers::NONE), &map, rec), [Action::PlayPause].into());
        assert_eq!(map.play_keys(), vec![Key::Space]);
        let mut space_jumps = map.clone();
        space_jumps.buttons.insert(0, Key::Space);
        assert_eq!(fired(press(Key::Space, Modifiers::NONE), &space_jumps, rec), [].into());
        assert_eq!(space_jumps.play_keys(), vec![]);
        // The commit key is the game's while recording (`App::record_keys` reads it held),
        // and what it does otherwise when it isn't: Enter renames.
        assert_eq!(fired(press(Key::Enter, Modifiers::NONE), &map, rec), [].into());
        assert_eq!(fired(press(Key::Enter, Modifiers::NONE), &map, normal), [Action::Rename].into());
        // Stepping and the speed go on while recording, unless their key plays the game.
        assert_eq!(fired(press(Key::ArrowRight, Modifiers::NONE), &map, rec), [Action::StepForward].into());
        assert_eq!(fired(press(Key::ArrowLeft, Modifiers::NONE), &map, rec), [Action::StepBack].into());
        assert_eq!(fired(press(Key::Minus, Modifiers::NONE), &map, rec), [Action::Slower].into());
        assert_eq!(fired(press(Key::Equals, Modifiers::NONE), &map, rec), [Action::Faster].into());
        assert_eq!(fired(press(Key::Plus, Modifiers::SHIFT), &map, normal), [Action::Faster].into());
        let mut arrows_play = map.clone();
        arrows_play.buttons.insert(7, Key::ArrowRight);
        assert_eq!(fired(press(Key::ArrowRight, Modifiers::NONE), &arrows_play, rec), [].into());
        assert_eq!(fired(press(Key::ArrowRight, Modifiers::NONE), &arrows_play, normal), [Action::StepForward].into());
        assert!(arrows_play.shadowed(Action::StepForward, &sc(Modifiers::NONE, Key::ArrowRight)));
        // Home, End and the rest stay off: they have nothing to do in a take.
        assert_eq!(fired(press(Key::Home, Modifiers::NONE), &map, rec), [].into());
        // A held key's repeats (egui marks a press of a key already down as one): stepping
        // repeats, play/pause doesn't.
        let held = |key| {
            let ctx = egui::Context::default();
            let mut out = vec![];
            for _ in 0..2 {
                frame(&ctx, press(key, Modifiers::NONE), |ui| out.push(ui.ctx().input_mut(|i| pressed(i, &map, normal, |_| true))));
            }
            out
        };
        assert_eq!(held(Key::Space), vec![[Action::PlayPause].into(), BTreeSet::new()]);
        assert_eq!(held(Key::ArrowRight), vec![[Action::StepForward].into(), [Action::StepForward].into()]);
        // Cmd+S saves whatever S plays.
        assert_eq!(fired(press(Key::S, Modifiers::COMMAND), &map, rec), [Action::Save].into());
        // A platform's Copy event is Copy.
        let copy = egui::RawInput { events: vec![egui::Event::Copy], ..Default::default() };
        assert_eq!(fired(copy, &map, normal), [Action::Copy].into());
    }

    #[test]
    fn a_waiting_cell_takes_the_key() {
        let ctx = egui::Context::default();
        let mut ed = KeymapEditor::new(&Keymap::default());
        ed.waiting = Some(Slot::Shortcut(Action::AddEvent, 0));
        let mut after = BTreeSet::new();
        frame(&ctx, press(Key::Space, Modifiers::NONE), |ui| {
            ed.capture(ui.ctx());
            after = ui.ctx().input_mut(|i| pressed(i, &Keymap::default(), Mode { recording: false }, |_| true));
        });
        // Space went to the cell, not to play/pause, and left Play/pause.
        assert!(after.is_empty());
        assert_eq!(ed.waiting, None);
        assert_eq!(ed.draft.shortcuts[&Action::AddEvent], vec![sc(Modifiers::NONE, Key::Space)]);
        assert_eq!(ed.draft.shortcuts[&Action::PlayPause], vec![]);
        // Escape stops waiting and binds nothing.
        ed.waiting = Some(Slot::Commit);
        frame(&ctx, press(Key::Escape, Modifiers::NONE), |ui| ed.capture(ui.ctx()));
        assert_eq!((ed.waiting, ed.draft.commit), (None, Some(Key::Enter)));
    }
}
