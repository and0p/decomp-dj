//! The menu bar and the keyboard shortcuts.

use crate::strings as t;
use crate::widgets::{KEEP_MENU_OPEN, KeepMenuOpen};
use crate::keys::{self, Action};
use crate::{App, Clean, Discard};
use eframe::egui;

impl App {
    pub(crate) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        // Menus ignore clicks inside them (CloseOnClickOutside) and are closed below on any
        // click that wasn't on a checkbox, so several boxes can be ticked in a row.
        let config = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let mut bar: Vec<egui::InnerResponse<Option<()>>> = vec![];
        egui::MenuBar::new().config(config).ui(ui, |ui| {
            bar.push(ui.menu_button(t::FILE_MENU, |ui| {
                if ui.button(t::NEW_PROJECT).on_hover_text(t::NEW_PROJECT_TIP).clicked() {
                    self.new_project();
                }
                if ui.button(t::OPEN_PROJECT).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().set_title(t::OPEN_A_PROJECT_FOLDER).pick_folder() {
                        self.discard_guard(Discard::Open(dir));
                    }
                }
                let n = self.unsaved().len();
                if ui.add_enabled(n > 0, egui::Button::new(format!("Save ({n} unsaved)")).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::Save))).on_hover_text(t::CTRL_S_TIP).clicked() {
                    self.save();
                }
                let sel = self.selected.clone().unwrap_or_default();
                let blocked = if self.selected.is_some() { self.save_one_blocked(&sel) } else { Some(t::NO_SEGMENT_SELECTED) };
                if ui.add_enabled(blocked.is_none(), egui::Button::new(t::SAVE_SELECTED_SEGMENT)).on_hover_text(t::WRITE_ONLY_THIS_SEGMENT_S_TIP).on_disabled_hover_text(blocked.unwrap_or("")).clicked() {
                    self.save_one(&sel);
                }
                let blocked = if self.selected.is_some() { self.revert_blocked(&sel) } else { Some(t::NO_SEGMENT_SELECTED) };
                if ui.add_enabled(blocked.is_none(), egui::Button::new(t::REVERT_SELECTED_SEGMENT)).on_hover_text(t::REVERT_SELECTED_SEGMENT_TIP).on_disabled_hover_text(blocked.unwrap_or("")).clicked() {
                    self.revert_one(&sel);
                }
                if ui.add_enabled(self.col.is_some(), egui::Button::new(t::RELOAD_ALL_FROM_DISK)).on_hover_text(t::RELOAD_ALL_FROM_DISK_TIP).clicked() {
                    self.discard_guard(Discard::Reload);
                }
                ui.separator();
                ui.add_enabled(false, egui::Button::new(t::OPTIONS)).on_disabled_hover_text(t::COMING_YOUR_GUI_PREFERENCES_FROM_TIP);
                if ui.button(t::KEYBOARD_MAPPING).on_hover_text(t::KEYBOARD_MAPPING_TIP).clicked() {
                    self.keyboard_mapping();
                }
                ui.separator();
                if ui.button(t::QUIT).clicked() {
                    self.discard_guard(Discard::Quit);
                }
            }));
            bar.push(ui.menu_button(t::EDIT_MENU, |ui| {
                let (ctx, keymap) = (ui.ctx().clone(), self.rec.keymap.clone());
                let sc = |a: Action| keymap.shortcut_text(&ctx, a);
                let undo_label = self.history.undo.last().map_or(t::UNDO.to_string(), |s| format!("Undo {}", s.label.to_lowercase()));
                if ui.add_enabled(!self.history.undo.is_empty(), egui::Button::new(undo_label).shortcut_text(sc(Action::Undo))).clicked() {
                    self.undo();
                }
                let redo_label = self.history.redo.last().map_or(t::REDO.to_string(), |s| format!("Redo {}", s.label.to_lowercase()));
                if ui.add_enabled(!self.history.redo.is_empty(), egui::Button::new(redo_label).shortcut_text(sc(Action::Redo))).clicked() {
                    self.redo();
                }
                ui.separator();
                let has_sel = !self.roll.selected_notes().is_empty();
                if ui.add_enabled(has_sel, egui::Button::new(t::CUT).shortcut_text(sc(Action::Cut))).clicked() {
                    self.cut();
                }
                if ui.add_enabled(has_sel, egui::Button::new(t::COPY).shortcut_text(sc(Action::Copy))).clicked() {
                    self.copy();
                }
                if ui.add_enabled(self.history.clip.is_some() && self.pb.is_some(), egui::Button::new(t::PASTE_AT_PLAY_CURSOR).shortcut_text(sc(Action::Paste))).clicked() {
                    self.paste();
                }
                ui.separator();
                if ui.add_enabled(self.selected.is_some(), egui::Button::new(t::SELECT_ALL).shortcut_text(sc(Action::SelectAll))).on_hover_text(t::SELECT_EVERY_PRESS_OF_THE_TIP).clicked() {
                    self.roll.select_all();
                }
                ui.checkbox(&mut self.roll.draw, t::DRAG_TO_DRAW_INPUTS).on_hover_text(
                    t::IN_THE_PIANO_ROLL_A,
                );
                ui.separator();
                let sel = self.selected.clone();
                let has = sel.is_some() && self.pb.is_some();
                if ui.add_enabled(has, egui::Button::new(t::NEW_CHILD_AT_END)).on_hover_text(t::NEW_CHILD_AT_END_TIP).clicked() {
                    self.new_child(sel.as_deref().unwrap());
                }
                if ui.add_enabled(self.col.is_some(), egui::Button::new(t::NEW_ROOT_SEGMENT)).on_hover_text(t::NEW_ROOT_TIP).clicked() {
                    self.new_root();
                }
                if ui.add_enabled(has, egui::Button::new(t::NEW_ROOT_SEGMENT_FROM_HERE)).on_hover_text(t::NEW_ROOT_SEGMENT_FROM_HERE_TIP).clicked() {
                    self.new_root_here();
                }
                if ui.add_enabled(sel.is_some(), egui::Button::new(t::DUPLICATE)).on_hover_text(t::DUP_TIP).clicked() {
                    self.ask_duplicate(sel.as_deref().unwrap());
                }
                if ui.add_enabled(has, egui::Button::new(t::BRANCH_AT_PLAYHEAD)).on_hover_text(t::BRANCH_AT_PLAYHEAD_TIP).clicked() {
                    self.split_here(true);
                }
                if ui.add_enabled(has, egui::Button::new(t::SPLIT_AT_PLAYHEAD)).on_hover_text(t::SPLIT_AT_PLAYHEAD_TIP).clicked() {
                    self.split_here(false);
                }
                if ui.add_enabled(self.can_trim(), egui::Button::new(t::TRIM_TO_PLAYHEAD).shortcut_text(sc(Action::TrimToPlayhead))).on_hover_text(t::TRIM_TO_PLAYHEAD_TIP).on_disabled_hover_text(if has { t::TRIM_NOTHING_TIP } else { t::NO_SEGMENT_SELECTED }).clicked() {
                    self.trim_here();
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new(t::ADD_EVENT_AT_PLAYHEAD).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::AddEvent))).clicked() {
                    self.add_event_here();
                }
                if ui.add_enabled(has, egui::Button::new(t::ADD_WRITE_AT_PLAYHEAD).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::AddWrite))).on_hover_text(t::ADD_WRITE_AT_PLAYHEAD_TIP).clicked() {
                    self.add_write_here();
                }
                if ui.add_enabled(sel.is_some(), egui::Button::new(t::PROPERTIES)).clicked() {
                    self.open_node_dialog(sel.as_deref().unwrap());
                }
                let joinable = sel.as_deref().is_some_and(|s| self.can_join(s));
                if ui.add_enabled(joinable, egui::Button::new(t::JOIN_WITH_PARENT_TITLE)).on_hover_text(t::JOIN_TIP).on_disabled_hover_text(t::ONLY_FOR_A_SEGMENT_WHOSE_TIP).clicked() {
                    self.join_with_parent(&sel.clone().unwrap());
                }
                let only = sel.as_deref().and_then(|s| self.only_child(s));
                if ui.add_enabled(only.is_some(), egui::Button::new(t::JOIN_WITH_ONLY_CHILD)).on_hover_text(t::JOIN_CHILD_TIP).on_disabled_hover_text(t::ONLY_FOR_A_SEGMENT_WITH_TIP).clicked() {
                    self.join_with_parent(&only.unwrap());
                }
                let chain = sel.as_deref().is_some_and(|s| self.only_child_run(s).len() >= 2);
                if ui.add_enabled(chain, egui::Button::new(t::JOIN_CHAIN)).on_hover_text(t::JOIN_CHAIN_TIP).on_disabled_hover_text(t::ONLY_WHERE_AT_LEAST_TWO_TIP).clicked() {
                    self.dlg.chain = Some((sel.clone().unwrap(), true));
                }
                ui.separator();
                if ui.add_enabled(sel.is_some(), egui::Button::new(t::MOVE_TO)).on_hover_text(t::MOVE_TIP).clicked() {
                    self.dlg.move_to = sel.clone().map(|s| (s, String::new()));
                }
                if ui.add_enabled(sel.is_some(), egui::Button::new(t::DELETE_MENU_ITEM)).on_hover_text(t::DELETE_TIP).clicked() {
                    self.dlg.delete = sel.clone();
                }
            }));
            bar.push(ui.menu_button(t::VIEW_MENU, |ui| {
                if ui.button(t::ZOOM_IN).clicked() {
                    self.roll.zoom(1.5);
                }
                if ui.button(t::ZOOM_OUT).clicked() {
                    self.roll.zoom(1.0 / 1.5);
                }
                ui.checkbox(&mut self.roll.follow, t::FOLLOW_PLAYHEAD).keep_open();
                ui.checkbox(&mut self.history.return_to_edit, t::RETURN_TO_THE_EDIT).keep_open().on_hover_text(t::RETURN_TO_THE_EDIT_TIP);
                ui.checkbox(&mut self.roll.all_buttons, t::SHOW_EVERY_JOYPAD_BUTTON).keep_open();
                ui.separator();
                ui.checkbox(&mut self.pad.open, t::STICK_PAD).keep_open().on_hover_text(t::STICK_PAD_TIP);
                ui.checkbox(&mut self.console.show, t::DEBUG_CONSOLE)
                    .keep_open()
                    .on_hover_text(t::A_LOG_BELOW_THE_COVERAGE_TIP);
            }));
            bar.push(ui.menu_button(t::PROJECT_MENU, |ui| {
                let db_on = self.session.as_ref().is_some_and(|s| s.cache.is_some());
                let idle = self.hydrating.is_none();
                if ui
                    .add_enabled(db_on && idle, egui::Button::new(t::VERIFY_ALL_SEGMENTS))
                    .on_hover_text(t::VERIFY_ALL_SEGMENTS_TIP)
                    .on_disabled_hover_text(t::NEEDS_THE_LOCAL_DATABASE_TIP)
                    .clicked()
                {
                    self.start_verify(None, Clean::Fill);
                }
                if ui
                    .add_enabled(self.col.is_some() && idle, egui::Button::new(t::REPLAY_EVERYTHING))
                    .on_hover_text(t::REPLAY_EVERYTHING_TIP)
                    .clicked()
                {
                    self.replay_everything();
                }
                ui.separator();
                let mut use_db = self.col.as_ref().and_then(|c| c.settings().ok()).and_then(|l| l.database).unwrap_or(true);
                if ui.add_enabled(self.col.is_some() && idle, egui::Checkbox::new(&mut use_db, t::USE_THE_LOCAL_DATABASE)).keep_open().on_hover_text(t::USE_THE_LOCAL_DATABASE_TIP).changed() {
                    self.set_database(use_db);
                }
                let mut coverage = self.col.as_ref().is_some_and(|c| c.coverage_on());
                if ui.add_enabled(self.col.is_some() && idle, egui::Checkbox::new(&mut coverage, t::TRACK_CODE_COVERAGE)).keep_open().on_hover_text(t::TRACK_CODE_COVERAGE_TIP).changed() {
                    self.set_project_coverage(coverage);
                }
                ui.separator();
                let has_col = self.col.is_some();
                if ui.add_enabled(has_col, egui::Button::new(t::SET_ROM)).clicked() {
                    if let Some(f) = rfd::FileDialog::new().set_title(t::CHOOSE_THE_ROM).pick_file() {
                        self.set_local(Some(f), None);
                    }
                }
                if ui.add_enabled(has_col, egui::Button::new(t::SET_CORE)).clicked() {
                    if let Some(f) = rfd::FileDialog::new().set_title(t::CHOOSE_THE_LIBRETRO_CORE).add_filter(t::LIBRETRO_CORE, &["so", "dylib", "dll"]).pick_file() {
                        self.set_local(None, Some(f));
                    }
                }
                if ui.add_enabled(has_col, egui::Button::new(t::PROJECT_SETTINGS)).on_hover_text(t::PROJECT_SETTINGS_TIP).clicked() {
                    self.project_settings();
                }
            }));
            bar.push(ui.menu_button(t::EMULATION_MENU, |ui| {
                let has = self.pb.is_some();
                if ui.add_enabled(has, egui::Button::new(if self.playing { t::PAUSE } else { t::PLAY }).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::PlayPause))).clicked() {
                    self.toggle_play();
                }
                if ui.add_enabled(has, egui::Button::new(t::STEP_FORWARD).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::StepForward))).clicked() {
                    self.step_by(1);
                }
                if ui.add_enabled(has, egui::Button::new(t::STEP_BACK).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::StepBack))).clicked() {
                    self.step_by(-1);
                }
                if ui.add_enabled(has, egui::Button::new(t::GO_TO_START).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::GoToStart))).clicked() {
                    self.playing = false;
                    self.seek(0);
                    self.roll.follow_to(0);
                }
                if ui.add_enabled(has, egui::Button::new(t::GO_TO_END).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::GoToEnd))).clicked() {
                    self.playing = false;
                    let end = self.pb.as_ref().map_or(0, |p| p.frames.saturating_sub(1));
                    self.seek(end);
                    self.roll.follow_to(end);
                }
                if ui.add_enabled(self.play.speed > 0, egui::Button::new(t::KEY_SLOWER).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::Slower))).clicked() {
                    self.change_speed(false);
                }
                if ui.add_enabled(self.play.speed + 1 < crate::SPEEDS.len(), egui::Button::new(t::KEY_FASTER).shortcut_text(self.rec.keymap.shortcut_text(ui.ctx(), Action::Faster))).clicked() {
                    self.change_speed(true);
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new(t::EXPORT_SAVE_RAM_MENU)).on_hover_text(t::EXPORT_SAVE_RAM_TIP).clicked() {
                    self.export_save_ram();
                }
                if ui.add_enabled(has, egui::Button::new(t::NEW_ROOT_SEGMENT_FROM_THIS_SAVE)).on_hover_text(t::NEW_ROOT_SEGMENT_FROM_THIS_SAVE_TIP).clicked() {
                    self.new_root_from_save();
                }
                ui.separator();
                let mut stores = self.play.stores;
                // Greyed out and unticked in a project that tracks no coverage (no
                // coverage.toml): there is none to gather, and the tip says where that is set.
                let project_coverage = self.col.as_ref().is_some_and(|c| c.coverage_on());
                let mut shown = stores.coverage && project_coverage;
                let coverage = ui.add_enabled(project_coverage, egui::Checkbox::new(&mut shown, t::TRACK_COVERAGE)).keep_open().on_hover_text(t::TRACK_COVERAGE_TIP).on_disabled_hover_text(t::NO_COVERAGE_IN_THIS_PROJECT).changed();
                if coverage {
                    stores.coverage = shown;
                }
                let snapshots = ui.add_enabled(self.col.is_some(), egui::Checkbox::new(&mut stores.snapshots, t::STORE_SNAPSHOTS)).keep_open().on_hover_text(t::STORE_SNAPSHOTS_TIP).changed();
                if coverage || snapshots {
                    self.set_stores(stores);
                }
                // Clicking the submenu's own button leaves the menu open, as egui does by default.
                ui.menu_button(format!("Snapshot memory: {} MB", self.max_memory_mb), |ui| {
                    for mb in [128, 256, 512, 1024, 2048, 4096] {
                        if ui.radio(self.max_memory_mb == mb, format!("{mb} MB")).clicked() {
                            self.set_max_memory(mb);
                        }
                    }
                })
                .response
                .keep_open();
            }));
            bar.push(ui.menu_button(t::COMPARE_MENU, |ui| self.compare_bar_menu(ui)));
            bar.push(ui.menu_button(t::MCP_MENU, |ui| self.agent_menu(ui)));
        });
        let open = bar.iter().any(|r| r.inner.is_some());
        let on_bar = bar.iter().any(|r| r.response.clicked());
        let clicked = ui.input(|i| i.pointer.any_click());
        let keep = ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(KEEP_MENU_OPEN)).unwrap_or(false));
        if open && clicked && !on_bar && !keep {
            egui::Popup::close_all(ui.ctx());
        }
    }

    /// The keyboard, once a frame before anything else reads it (keys.rs). A key cell
    /// waiting for a press takes the key and nothing else acts on it; a focused text field
    /// keeps every key; otherwise the actions whose shortcuts were pressed run.
    pub(crate) fn shortcuts(&mut self, ctx: &egui::Context) {
        self.roll.keys.clear();
        if let Some(ed) = self.waiting_keys() {
            ed.capture(ctx);
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let mode = keys::Mode { recording: self.rec.recording };
        // The roll's keys only with presses selected, so Escape and Delete are free otherwise.
        let has_sel = !self.roll.selected_notes().is_empty();
        let fired = ctx.input_mut(|i| keys::pressed(i, &self.rec.keymap, mode, |a| !a.is_roll() || has_sel));
        self.roll.keys = fired.iter().copied().filter(|a| a.is_roll()).collect();
        let on = |a: Action| fired.contains(&a);
        if on(Action::StopRecording) {
            self.set_recording(false);
        }
        if on(Action::Redo) {
            self.redo();
        } else if on(Action::Undo) {
            self.undo();
        }
        if on(Action::Cut) {
            self.cut();
        } else if on(Action::Copy) {
            self.copy();
        }
        if on(Action::Paste) {
            self.paste();
        }
        if on(Action::SelectAll) && self.selected.is_some() {
            self.roll.select_all();
        }
        let rename = on(Action::Rename);
        if rename && self.dlg.node.is_none() && self.dlg.frame.is_none() && self.dlg.event.is_none() && self.dlg.renaming.is_none() {
            if let (Some(id), Some(col)) = (&self.selected, &self.col) {
                let title = col.segments[id].title().to_string();
                self.dlg.renaming = Some((id.clone(), title, true));
                // Make sure the row is visible.
                if self.side.hoist.as_ref().is_some_and(|h| col.chain(id).is_ok_and(|c| !c.contains(&h.as_str()))) {
                    self.side.hoist = None;
                }
            }
        }
        if on(Action::AddEvent) && self.pb.is_some() {
            self.add_event_here();
        }
        if on(Action::AddWrite) && self.pb.is_some() {
            self.add_write_here();
        }
        if on(Action::TrimToPlayhead) && self.can_trim() {
            self.trim_here();
        }
        if on(Action::PlayPause) {
            self.toggle_play();
        }
        if on(Action::StepForward) {
            self.step_by(1);
        }
        if on(Action::StepBack) {
            self.step_by(-1);
        }
        if on(Action::Slower) {
            self.change_speed(false);
        }
        if on(Action::Faster) {
            self.change_speed(true);
        }
        if on(Action::GoToStart) {
            self.playing = false;
            self.seek(0);
            self.roll.follow_to(0);
        }
        if on(Action::GoToEnd) {
            self.playing = false;
            let e = self.pb.as_ref().map_or(0, |p| p.frames.saturating_sub(1));
            self.seek(e);
            self.roll.follow_to(e);
        }
        if on(Action::Save) {
            self.save();
        }
    }

    /// The key cell waiting for a press, in the settings or the keyboard mapping dialog.
    fn waiting_keys(&mut self) -> Option<&mut keys::KeymapEditor> {
        if self.dlg.settings.as_ref().is_some_and(|s| s.keys.waiting.is_some()) {
            return self.dlg.settings.as_mut().map(|s| &mut s.keys);
        }
        self.dlg.mapping.as_mut().filter(|m| m.waiting.is_some())
    }
}
