//! A segment's lines that aren't inputs (docs/gui.md#events-and-writes): events, RAM writes,
//! resets, device changes, RNG lines and screenshots. Every change goes through
//! `App::line_edit`, one undo step each, typed (`Command`) rather than as text. Events have
//! their own small editor by their marker (`EventEditor`, the Add event shortcut); the
//! frame dialog (`FrameDialog`, a click on any other marker) lists every line on a frame
//! with a form for each kind, and keeps the raw text a click away.

use crate::strings as t;
use crate::App;
use dj_core::format::{device_from_name, device_name, parse_body_line, Command};
use eframe::egui::{self, RichText};

/// What a kind of line is called, in the undo history and the frame dialog.
fn kind(c: &Command) -> &'static str {
    match c {
        Command::Event { .. } => t::LINE_EVENT,
        Command::Write { .. } => t::LINE_WRITE,
        Command::Device { .. } => t::LINE_DEVICE,
        Command::Reset => t::LINE_RESET,
        Command::Screenshot => t::LINE_SCREENSHOT,
        Command::Rng { .. } => t::LINE_RNG,
        Command::Input { .. } => t::LINE_INPUT,
    }
}

/// One line as the frame dialog lists it: its marker's glyph and what it does.
fn summary(c: &Command) -> String {
    match c {
        Command::Event { text, pos: Some((x, y)) } => format!("⚑ {text}  (at {x},{y})"),
        Command::Event { text, pos: None } => format!("⚑ {text}"),
        Command::Write { region, address, bytes, at } => {
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            let at = at.as_ref().map(|(r, o)| format!(", when {r}:0x{o:X} runs")).unwrap_or_default();
            format!("✏ {region} 0x{address:X} ← {}{at}", hex.join(" "))
        }
        Command::Device { port, device } => format!("◆ P{} → {}", port + 1, device_name(*device)),
        Command::Reset => format!("⟲ {}", t::LINE_RESET_SUMMARY),
        Command::Screenshot => format!("▣ {}", t::LINE_SCREENSHOT_SUMMARY),
        Command::Rng { name, count } => format!("🎲 {name} × {count}"),
        Command::Input { .. } => c.text(),
    }
}

/// A change to one of the selected segment's lines.
pub(crate) enum LineEdit {
    Add(u64, Command),
    Set(usize, Command),
    Delete(usize),
    Move(usize, u64),
    /// New text and a new frame at once.
    MoveSet(usize, u64, Command),
    /// A line typed as text: on `frame`, new (None) or in place of a line.
    Raw(u64, Option<usize>, String),
}

impl App {
    /// Makes one change to the selected segment's lines, as one undo step. A change to an
    /// event or a screenshot keeps every hash; any other drops those after it. Returns the
    /// line's number afterwards (None once deleted), or why nothing changed.
    pub(crate) fn line_edit(&mut self, e: LineEdit) -> Result<Option<usize>, String> {
        let (Some(col), Some(id)) = (&self.col, self.selected.clone()) else { return Err(t::NO_SEGMENT_SELECTED.into()) };
        let r = &col.segments[&id];
        let line = |n: usize| r.lines.iter().find(|l| l.line_no == n).map(|l| (l.frame, l.command.clone())).ok_or_else(|| t::LINE_GONE.to_string());
        let e = match e {
            LineEdit::Raw(frame, n, text) => {
                let frame = match n {
                    Some(n) => line(n)?.0,
                    None => frame,
                };
                let (_, c) = parse_body_line(&format!("{frame} {}", text.trim())).map_err(|e| format!("{e:#}"))?;
                match n {
                    Some(n) => LineEdit::Set(n, c),
                    None => LineEdit::Add(frame, c),
                }
            }
            e => e,
        };
        let (old, new) = match &e {
            LineEdit::Add(f, c) => (None, Some((*f, c.clone()))),
            LineEdit::Set(n, c) => {
                let o = line(*n)?;
                (Some(o.clone()), Some((o.0, c.clone())))
            }
            LineEdit::Delete(n) => (Some(line(*n)?), None),
            LineEdit::Move(n, f) => {
                let o = line(*n)?;
                (Some(o.clone()), Some((*f, o.1)))
            }
            LineEdit::MoveSet(n, f, c) => (Some(line(*n)?), Some((*f, c.clone()))),
            LineEdit::Raw(..) => unreachable!(),
        };
        if old == new {
            return Ok(match e {
                LineEdit::Set(n, _) | LineEdit::Move(n, _) | LineEdit::MoveSet(n, ..) => Some(n),
                _ => None,
            });
        }
        let what = kind(&new.as_ref().or(old.as_ref()).expect("one side is there").1);
        let label = match &e {
            LineEdit::Add(..) => format!("Add {what}"),
            LineEdit::Set(..) | LineEdit::MoveSet(..) => format!("Edit {what}"),
            LineEdit::Delete(..) => format!("Delete {what}"),
            _ => format!("Move {what}"),
        };
        // Made on a copy first, so a line that doesn't read back leaves no undo step.
        let mut edited = r.clone();
        let n = match &e {
            LineEdit::Add(f, c) => edited.insert_command(*f, c).map(Some),
            LineEdit::Set(n, c) => edited.set_command(*n, Some(c)).map(|_| Some(*n)),
            LineEdit::Delete(n) => edited.set_command(*n, None).map(|_| None),
            LineEdit::Move(n, f) => edited.move_line(*n, *f).map(Some),
            // On its own frame it stays where it is among that frame's lines.
            LineEdit::MoveSet(n, f, c) if old.as_ref().is_some_and(|o| o.0 == *f) => edited.set_command(*n, Some(c)).map(|_| Some(*n)),
            LineEdit::MoveSet(n, f, c) => edited.set_command(*n, Some(c)).and_then(|_| edited.move_line(*n, *f)).map(Some),
            LineEdit::Raw(..) => unreachable!(),
        }
        .map_err(|e| format!("{e:#}"))?;
        if !self.remember(&label, &[&id]) {
            return Err(String::new());
        }
        let Some(col) = &mut self.col else { return Err(String::new()) };
        col.segments.insert(id.clone(), edited);
        self.edited.insert(id.clone());
        self.roll.invalidate();
        let changes = old.iter().chain(&new).filter(|(_, c)| c.changes_state()).map(|(f, _)| *f).min();
        if let Some(from) = changes {
            self.invalidate_from(&id, from);
        } else if let (Some(col), Some(s), Some(pb)) = (&self.col, &self.session, &mut self.pb) {
            // Only a note changed (an event): the content is the same, so the pass being
            // played goes on, and takes a snapshot at a marker it has yet to reach.
            if let Some(rec) = pb.rec.as_mut().filter(|_| pb.id == id) {
                s.note_markers(col, rec);
            }
        }
        self.refresh_frame_dialog();
        Ok(n)
    }

    /// The memory regions a write can name, with their sizes (BUS: the core's memory map).
    fn write_regions(&self) -> Vec<(String, Option<usize>)> {
        let Some(s) = &self.session else { return vec![] };
        let mut out: Vec<(String, Option<usize>)> = ["RAM", "SRAM", "VRAM", "RTC"]
            .into_iter()
            .filter_map(|r| dj_core::libretro::region_memory_id(r).and_then(|id| s.core.memory_view(id)).filter(|m| !m.is_empty()).map(|m| (r.to_string(), Some(m.len()))))
            .collect();
        if s.core.bus_read(0).is_some() {
            out.push(("BUS".into(), None));
        }
        out
    }

    /// `n` bytes at `address` of `region` in the core's memory now, if it has them.
    fn peek(&self, region: &str, address: u64, n: usize) -> Option<Vec<u8>> {
        let s = self.session.as_ref()?;
        let a = address as usize;
        if region == "BUS" {
            return (a..a + n).map(|x| s.core.bus_read(x)).collect();
        }
        let m = s.core.memory_view(dj_core::libretro::region_memory_id(region)?)?;
        m.get(a..a.checked_add(n)?).map(<[u8]>::to_vec)
    }

    // ---- The event editor ----

    /// Add event (the shortcut, the Edit menu): a new event on the frame shown.
    pub(crate) fn add_event_here(&mut self) {
        let Some(f) = self.pb.as_ref().map(|p| p.shown().unwrap_or(0)) else { return };
        self.open_event_editor(f, None, self.roll.lane_point(f));
    }

    /// Opens the event editor on `frame`: a new event (`line` None) or the one on that line.
    /// `at`: where it opens (under the marker); None, mid-window.
    pub(crate) fn open_event_editor(&mut self, frame: u64, line: Option<usize>, at: Option<egui::Pos2>) {
        let (text, pos) = match line.and_then(|n| self.selected_line(n)) {
            Some((_, Command::Event { text, pos })) => (text, pos),
            _ => (String::new(), None),
        };
        self.dlg.event = Some(EventEditor { frame, line, text, pos, at, focus: true, error: None });
    }

    /// Line `n` of the selected segment: its frame and command.
    fn selected_line(&self, n: usize) -> Option<(u64, Command)> {
        let r = self.col.as_ref()?.segments.get(self.selected.as_ref()?)?;
        r.lines.iter().find(|l| l.line_no == n).map(|l| (l.frame, l.command.clone()))
    }

    pub(crate) fn event_editor(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg.event.take() else { return };
        let frames = self.pb.as_ref().map_or(1, |p| p.frames.max(1));
        let (mut save, mut again, mut delete, mut close) = (false, false, false, false);
        let title = if d.line.is_some() { t::EVENT_EDIT_TITLE } else { t::EVENT_ADD_TITLE };
        let mut w = egui::Window::new(title).id(egui::Id::unique("event_editor")).collapsible(false).resizable(false);
        w = match d.at {
            Some(at) => w.pivot(egui::Align2::CENTER_TOP).fixed_pos(at),
            None => w.anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)),
        };
        w.show(ctx, |ui| {
            let out = egui::TextEdit::singleline(&mut d.text).id_salt("event_editor_text").desired_width(300.0).hint_text(t::EVENT_HINT).show(ui);
            let id = out.response.response.id;
            if std::mem::take(&mut d.focus) {
                // The caret goes after what is there, ready to type.
                out.response.response.request_focus();
                let mut state = out.state.clone();
                let end = egui::text::CCursor::new(d.text.chars().count());
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                state.store(ui.ctx(), id);
            }
            if out.response.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
                again = ui.input(|i| i.modifiers.shift);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            ui.horizontal(|ui| {
                ui.label(t::FRAME_LABEL);
                ui.add(egui::DragValue::new(&mut d.frame).range(0..=frames - 1)).on_hover_text(t::EVENT_FRAME_TIP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    save |= ui.button(if d.line.is_some() { t::SAVE_TITLE } else { t::ADD }).on_hover_text(t::EVENT_SAVE_TIP).clicked();
                    if d.line.is_some() && ui.button(t::DELETE).clicked() {
                        delete = true;
                    }
                    close |= ui.button(t::CANCEL).clicked();
                });
            });
            if let Some(e) = &d.error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        });
        if close {
            return;
        }
        if delete {
            if let Some(n) = d.line {
                match self.line_edit(LineEdit::Delete(n)) {
                    Ok(_) => return,
                    Err(e) => d.error = Some(e).filter(|e| !e.is_empty()),
                }
            }
        } else if save {
            if d.text.trim().is_empty() {
                d.error = Some(t::EVENT_NEEDS_TEXT.into());
            } else {
                let c = Command::Event { text: d.text.trim().to_string(), pos: d.pos };
                let done = match d.line {
                    Some(n) => self.line_edit(LineEdit::MoveSet(n, d.frame, c)),
                    None => self.line_edit(LineEdit::Add(d.frame, c)),
                };
                match done {
                    // Shift+Enter: another new event on the same frame.
                    Ok(_) if again => {
                        let at = d.at;
                        self.open_event_editor(d.frame, None, at);
                        return;
                    }
                    Ok(_) => return,
                    Err(e) => d.error = Some(e).filter(|e| !e.is_empty()),
                }
            }
        }
        self.dlg.event = Some(d);
    }

    // ---- The frame dialog ----

    /// A click on a marker that isn't a lone event: every line on `frame`.
    pub(crate) fn open_frame_dialog(&mut self, frame: u64) {
        self.dlg.frame = Some(FrameDialog { frame, rows: vec![], checkpoints: vec![], form: None, raw: false, raw_rows: vec![], raw_new: String::new(), error: None });
        self.refresh_frame_dialog();
    }

    /// Add RAM write (the shortcut, the Edit menu): the frame dialog on the frame shown, with
    /// a new write's form open.
    pub(crate) fn add_write_here(&mut self) {
        let Some(f) = self.pb.as_ref().map(|p| p.shown().unwrap_or(0)) else { return };
        self.open_frame_dialog(f);
        let region = self.write_regions().first().map(|(r, _)| r.clone()).unwrap_or_else(|| "RAM".into());
        if let Some(d) = &mut self.dlg.frame {
            d.form = Some((None, Form::Write(WriteForm { region, ..Default::default() })));
        }
    }

    /// Reads the frame dialog's lines again (after an edit, an undo), and closes the event
    /// editor when its event has gone.
    pub(crate) fn refresh_frame_dialog(&mut self) {
        if let Some(n) = self.dlg.event.as_ref().and_then(|e| e.line) {
            if !matches!(self.selected_line(n), Some((_, Command::Event { .. }))) {
                self.dlg.event = None;
            }
        }
        let (Some(col), Some(id), Some(d)) = (&self.col, &self.selected, &mut self.dlg.frame) else { return };
        let r = &col.segments[id];
        let on_frame = r.lines.iter().filter(|l| l.frame == d.frame && !matches!(l.command, Command::Input { .. }));
        d.rows = on_frame.clone().map(|l| (l.line_no, l.command.clone())).collect();
        d.raw_rows = on_frame.filter_map(|l| r.line_command_text(l.line_no).map(|t| (l.line_no, t))).collect();
        d.checkpoints = r.checkpoints().unwrap_or_default().into_iter().filter(|(f, _)| *f == d.frame).map(|(_, h)| h).collect();
        if d.form.as_ref().is_some_and(|(n, _)| n.is_some_and(|n| !d.rows.iter().any(|(m, _)| *m == n))) {
            d.form = None;
        }
    }

    pub(crate) fn frame_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dlg.frame.take() else { return };
        let regions = self.write_regions();
        // What the write being edited would overwrite, as the core has it now.
        let shown = self.pb.as_ref().and_then(|p| p.shown());
        let now = match &d.form {
            Some((_, Form::Write(w))) => w.target().and_then(|(r, a, n)| self.peek(&r, a, n)),
            _ => None,
        };
        let mem = Memory { regions: &regions, now: now.as_deref(), shown };
        let mut edit: Option<LineEdit> = None;
        let mut out: Option<(Option<usize>, FormOut)> = None;
        let mut open = true;
        egui::Window::new(format!("Frame {}", d.frame)).id(egui::Id::unique("frame_dialog")).open(&mut open).collapsible(false).default_width(480.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t::FRAME_LINES_ABOUT).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(&mut d.raw, t::RAW).on_hover_text(t::RAW_TIP);
                });
            });
            ui.add_space(4.0);
            if d.raw {
                raw_ui(ui, &mut d, &mut edit);
                return;
            }
            if d.rows.is_empty() {
                ui.label(RichText::new(t::NO_LINES_ON_THIS_FRAME).italics());
            }
            for (n, c) in d.rows.clone() {
                let editing = d.form.as_ref().is_some_and(|(m, _)| *m == Some(n));
                ui.horizontal(|ui| {
                    ui.label(summary(&c));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(t::DELETE).clicked() {
                            edit = Some(LineEdit::Delete(n));
                        }
                        if !editing && Form::from(&c).is_some() && ui.small_button(t::EDIT).clicked() {
                            d.form = Form::from(&c).map(|f| (Some(n), f));
                            d.error = None;
                        }
                    });
                });
                if editing {
                    if let Some((_, f)) = &mut d.form {
                        let pos = if let Command::Event { pos, .. } = &c { *pos } else { None };
                        out = form_ui(ui, f, &mem, false, pos).map(|o| (Some(n), o)).or(out.take());
                    }
                }
            }
            for h in &d.checkpoints {
                ui.label(RichText::new(format!("✔ {}", t::CHECKPOINT_HERE)).color(egui::Color32::from_rgb(92, 184, 92))).on_hover_text(format!("{h}\n\n{}", t::CHECKPOINT_TIP));
            }
            ui.separator();
            match &mut d.form {
                Some((None, f)) => {
                    ui.label(RichText::new(format!("New {}", f.kind())).strong());
                    out = form_ui(ui, f, &mem, true, None).map(|o| (None, o));
                }
                _ => {
                    ui.menu_button(t::ADD_LINE_MENU, |ui| {
                        let region = regions.first().map(|(r, _)| r.clone()).unwrap_or_else(|| "RAM".into());
                        for (label, f) in [
                            (t::LINE_EVENT, Form::Event(String::new())),
                            (t::LINE_WRITE, Form::Write(WriteForm { region, ..Default::default() })),
                            (t::LINE_RESET, Form::Reset),
                            (t::LINE_DEVICE, Form::Device { port: 1, device: "JOYPAD".into() }),
                            (t::LINE_RNG, Form::Rng { name: String::new(), count: 1 }),
                            (t::LINE_SCREENSHOT, Form::Screenshot),
                        ] {
                            if ui.button(label).clicked() {
                                d.form = Some((None, f));
                                d.error = None;
                            }
                        }
                    });
                }
            }
            if let Some(e) = &d.error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        });
        match out {
            Some((_, FormOut::Cancel)) => {
                d.form = None;
                d.error = None;
            }
            Some((_, FormOut::Save(Err(e)))) => d.error = Some(e),
            Some((Some(n), FormOut::Save(Ok(c)))) => edit = Some(LineEdit::Set(n, c)),
            Some((None, FormOut::Save(Ok(c)))) => edit = Some(LineEdit::Add(d.frame, c)),
            None => {}
        }
        self.dlg.frame = open.then_some(d);
        if let Some(e) = edit {
            let closes_form = !matches!(e, LineEdit::Delete(_));
            match self.line_edit(e) {
                Ok(_) => {
                    if let Some(d) = &mut self.dlg.frame {
                        d.error = None;
                        if closes_form {
                            d.form = None;
                            d.raw_new.clear();
                        }
                    }
                }
                Err(e) if !e.is_empty() => {
                    if let Some(d) = &mut self.dlg.frame {
                        d.error = Some(e);
                    }
                }
                Err(_) => {}
            }
        }
    }
}

/// The event editor: one event's text, by its marker.
pub(crate) struct EventEditor {
    frame: u64,
    /// The event's line; None for a new one.
    line: Option<usize>,
    text: String,
    /// Its `@x,y`, kept as it was.
    pos: Option<(i32, i32)>,
    at: Option<egui::Pos2>,
    /// Put the caret in the text on the next draw.
    focus: bool,
    error: Option<String>,
}

/// The lines on one frame.
pub(crate) struct FrameDialog {
    frame: u64,
    rows: Vec<(usize, Command)>,
    /// Hashes recorded on this frame (not lines: shown, not edited).
    checkpoints: Vec<String>,
    /// The form open: for a line (Some) or a new one (None).
    form: Option<(Option<usize>, Form)>,
    /// The lines as text, as the segment file has them.
    raw: bool,
    raw_rows: Vec<(usize, String)>,
    raw_new: String,
    error: Option<String>,
}

/// A form for one kind of line.
enum Form {
    Event(String),
    Write(WriteForm),
    Device { port: u32, device: String },
    Rng { name: String, count: u64 },
    Reset,
    Screenshot,
}

impl Form {
    fn from(c: &Command) -> Option<Form> {
        Some(match c {
            Command::Event { text, .. } => Form::Event(text.clone()),
            Command::Write { region, address, bytes, at } => Form::Write(WriteForm {
                region: region.clone(),
                address: format!("{address:X}"),
                bytes: bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
                at: at.is_some(),
                at_region: at.as_ref().map(|a| a.0.clone()).unwrap_or_default(),
                at_offset: at.as_ref().map(|a| format!("{:X}", a.1)).unwrap_or_default(),
            }),
            Command::Device { port, device } => Form::Device { port: port + 1, device: device_name(*device) },
            Command::Rng { name, count } => Form::Rng { name: name.clone(), count: *count },
            // Nothing to edit: delete it instead.
            Command::Reset | Command::Screenshot | Command::Input { .. } => return None,
        })
    }

    fn kind(&self) -> &'static str {
        match self {
            Form::Event(_) => t::LINE_EVENT,
            Form::Write(_) => t::LINE_WRITE,
            Form::Device { .. } => t::LINE_DEVICE,
            Form::Rng { .. } => t::LINE_RNG,
            Form::Reset => t::LINE_RESET,
            Form::Screenshot => t::LINE_SCREENSHOT,
        }
    }

    /// The line the form describes, or what is wrong with it. An event keeps `pos`.
    fn command(&self, pos: Option<(i32, i32)>) -> Result<Command, String> {
        Ok(match self {
            Form::Event(text) if text.trim().is_empty() => return Err(t::EVENT_NEEDS_TEXT.into()),
            Form::Event(text) => Command::Event { text: text.trim().to_string(), pos },
            Form::Write(w) => w.command()?,
            Form::Device { port, device } => {
                if *port == 0 {
                    return Err(t::PORTS_START_AT_1.into());
                }
                Command::Device { port: port - 1, device: device_from_name(device).map_err(|e| format!("{e:#}"))? }
            }
            Form::Rng { name, .. } if name.trim().is_empty() || name.contains(char::is_whitespace) => return Err(t::RNG_NEEDS_NAME.into()),
            Form::Rng { name, count } => Command::Rng { name: name.trim().to_string(), count: *count },
            Form::Reset => Command::Reset,
            Form::Screenshot => Command::Screenshot,
        })
    }
}

/// A RAM write's fields as typed: hex without `0x` (it is allowed too).
#[derive(Default)]
struct WriteForm {
    region: String,
    address: String,
    bytes: String,
    /// Made when an instruction runs, not before the frame.
    at: bool,
    at_region: String,
    at_offset: String,
}

fn hex(s: &str) -> Result<u64, String> {
    let t = s.trim();
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    u64::from_str_radix(t, 16).map_err(|_| format!("\"{}\" isn't a hex number", s.trim()))
}

impl WriteForm {
    fn byte_list(&self) -> Result<Vec<u8>, String> {
        let bytes: Vec<u8> = self.bytes.split(|c: char| c.is_whitespace() || c == ',').filter(|b| !b.is_empty()).map(|b| hex(b).and_then(|v| u8::try_from(v).map_err(|_| format!("{b} is more than a byte (FF)")))).collect::<Result<_, _>>()?;
        if bytes.is_empty() {
            return Err(t::WRITE_NEEDS_BYTES.into());
        }
        Ok(bytes)
    }

    fn command(&self) -> Result<Command, String> {
        if self.region.trim().is_empty() {
            return Err(t::WRITE_NEEDS_REGION.into());
        }
        let address = hex(&self.address)?;
        let bytes = self.byte_list()?;
        let at = if self.at {
            if self.at_region.trim().is_empty() {
                return Err(t::WRITE_NEEDS_AT_REGION.into());
            }
            Some((self.at_region.trim().to_ascii_uppercase(), hex(&self.at_offset)?))
        } else {
            None
        };
        Ok(Command::Write { region: self.region.trim().to_ascii_uppercase(), address, bytes, at })
    }

    /// The bytes the write covers: region, address and count, once they read.
    fn target(&self) -> Option<(String, u64, usize)> {
        Some((self.region.trim().to_ascii_uppercase(), hex(&self.address).ok()?, self.byte_list().ok()?.len()))
    }
}

/// What a form's buttons asked for.
enum FormOut {
    /// The line the form makes (or why it can't).
    Save(Result<Command, String>),
    Cancel,
}

/// The core's memory as a write form shows it.
struct Memory<'a> {
    regions: &'a [(String, Option<usize>)],
    /// What the write would overwrite, as the core has it now, and the frame shown.
    now: Option<&'a [u8]>,
    shown: Option<u64>,
}

/// A form, with Save (Add, for a new line) and Cancel. `pos`: an event's position, kept.
fn form_ui(ui: &mut egui::Ui, f: &mut Form, mem: &Memory, new: bool, pos: Option<(i32, i32)>) -> Option<FormOut> {
    let (regions, now, shown) = (mem.regions, mem.now, mem.shown);
    let mut enter = false;
    let mut cancel = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        let mut field = |ui: &mut egui::Ui, text: &mut String, width: f32, hint: &str| {
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(width).hint_text(hint));
            enter |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            r
        };
        match f {
            Form::Event(text) => {
                field(ui, text, 360.0, t::EVENT_HINT);
            }
            Form::Write(w) => {
                egui::Grid::new("write_form").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label(t::WRITE_REGION);
                    egui::ComboBox::from_id_salt("write_region").selected_text(w.region.clone()).show_ui(ui, |ui| {
                        for (r, size) in regions {
                            let label = size.map_or_else(|| format!("{r} (memory map)"), |s| format!("{r} ({s} bytes)"));
                            ui.selectable_value(&mut w.region, r.clone(), label);
                        }
                    });
                    ui.end_row();
                    ui.label(t::WRITE_ADDRESS);
                    field(ui, &mut w.address, 120.0, "0451");
                    ui.end_row();
                    ui.label(t::WRITE_BYTES);
                    field(ui, &mut w.bytes, 260.0, "63 0A");
                    ui.end_row();
                    ui.label("");
                    let now_text = match (now, shown) {
                        (Some(b), Some(s)) => format!("{} {}", t::WRITE_NOW, b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")) + &format!("  (after frame {s})"),
                        (Some(b), None) => format!("{} {}", t::WRITE_NOW, b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")),
                        _ => String::new(),
                    };
                    ui.label(RichText::new(now_text).weak().small()).on_hover_text(t::WRITE_NOW_TIP);
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut w.at, t::WRITE_AT).on_hover_text(t::WRITE_AT_TIP);
                    ui.end_row();
                    if w.at {
                        ui.label(t::WRITE_AT_REGION);
                        ui.horizontal(|ui| {
                            field(ui, &mut w.at_region, 60.0, "PRG");
                            ui.label(":");
                            field(ui, &mut w.at_offset, 100.0, "0197");
                        });
                        ui.end_row();
                    }
                });
            }
            Form::Device { port, device } => {
                ui.horizontal(|ui| {
                    ui.label(t::DEVICE_PORT);
                    ui.add(egui::DragValue::new(port).range(1..=8).prefix("P"));
                    egui::ComboBox::from_id_salt("device_kind").selected_text(device.clone()).show_ui(ui, |ui| {
                        for d in ["JOYPAD", "MOUSE", "KEYBOARD", "LIGHTGUN", "ANALOG", "POINTER", "NONE"] {
                            ui.selectable_value(device, d.to_string(), d);
                        }
                    });
                });
            }
            Form::Rng { name, count } => {
                ui.horizontal(|ui| {
                    ui.label(t::RNG_NAME);
                    field(ui, name, 140.0, "enemy");
                    ui.label(t::RNG_COUNT);
                    ui.add(egui::DragValue::new(count).range(1..=u64::MAX));
                });
            }
            Form::Reset => {
                ui.label(RichText::new(t::RESET_ABOUT).weak());
            }
            Form::Screenshot => {
                ui.label(RichText::new(t::SCREENSHOT_ABOUT).weak());
            }
        }
        ui.horizontal(|ui| {
            enter |= ui.button(if new { t::ADD } else { t::SAVE_TITLE }).clicked();
            cancel = ui.button(t::CANCEL).clicked();
        });
    });
    if cancel {
        Some(FormOut::Cancel)
    } else if enter {
        Some(FormOut::Save(f.command(pos)))
    } else {
        None
    }
}

/// The lines as text: each editable in place, and a new one.
fn raw_ui(ui: &mut egui::Ui, d: &mut FrameDialog, edit: &mut Option<LineEdit>) {
    if d.raw_rows.is_empty() {
        ui.label(RichText::new(t::NO_LINES_ON_THIS_FRAME).italics());
    }
    for (n, text) in &mut d.raw_rows {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(text).desired_width(340.0).font(egui::TextStyle::Monospace));
            if ui.button(t::APPLY).clicked() {
                *edit = Some(LineEdit::Raw(d.frame, Some(*n), text.clone()));
            }
            if ui.button(t::DELETE).clicked() {
                *edit = Some(LineEdit::Delete(*n));
            }
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        let te = ui.add(egui::TextEdit::singleline(&mut d.raw_new).desired_width(340.0).font(egui::TextStyle::Monospace).hint_text("[EVENT] Boss appears"));
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button(t::ADD).clicked() || enter) && !d.raw_new.trim().is_empty() {
            *edit = Some(LineEdit::Raw(d.frame, None, d.raw_new.clone()));
        }
    });
    ui.label(RichText::new(t::A_WRITE_TAKES_ANY_NUMBER).weak().small());
    if let Some(e) = &d.error {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_make_lines() {
        let w = WriteForm { region: "ram".into(), address: "0x451".into(), bytes: "63, 0a".into(), ..Default::default() };
        assert_eq!(w.command().unwrap().text(), "[WRITE] RAM 0x451 63 0A");
        assert_eq!(w.target(), Some(("RAM".into(), 0x451, 2)));
        let at = WriteForm { at: true, at_region: "prg".into(), at_offset: "197".into(), ..w };
        assert_eq!(at.command().unwrap().text(), "[WRITE] RAM 0x451 63 0A @PRG:0x197");
        assert!(WriteForm { bytes: "100".into(), region: "RAM".into(), address: "0".into(), ..Default::default() }.command().is_err());
        assert!(WriteForm { bytes: String::new(), region: "RAM".into(), address: "0".into(), ..Default::default() }.command().is_err());
        assert!(Form::Event("  ".into()).command(None).is_err());
        assert_eq!(Form::Event(" Boss ".into()).command(Some((1, 2))).unwrap().text(), "[EVENT @1,2] Boss");
        assert_eq!(Form::Device { port: 2, device: "MOUSE".into() }.command(None).unwrap().text(), "[DEVICE] P2 MOUSE");
        assert!(Form::Rng { name: "two words".into(), count: 1 }.command(None).is_err());
        // A line's form gives back the same line.
        for line in ["[EVENT] x", "[WRITE] RAM 0x10 01 02 @PRG:0x197", "[DEVICE] P2 MOUSE", "[RNG] enemy 3"] {
            let (_, c) = parse_body_line(&format!("0 {line}")).unwrap();
            assert_eq!(Form::from(&c).unwrap().command(None).unwrap(), c, "{line}");
        }
    }
}
