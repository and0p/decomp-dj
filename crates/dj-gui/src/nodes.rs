//! Changes to the tree of segments: joining, deleting, moving, duplicating, splitting and making new ones, and the segment and frame dialogs' work.

use crate::strings as t;
use crate::widgets::col_title;
use crate::{App, NodeDialog, StartFile};
use anyhow::{anyhow, Result};
use eframe::egui::{self, RichText};
use std::collections::HashSet;

impl App {
    /// A segment can be joined into its parent when it is the parent's only child.
    pub(crate) fn can_join(&self, id: &str) -> bool {
        self.col.as_ref().is_some_and(|col| dj_core::edit::can_join(col, id))
    }

    /// The only child of `id`, when it has exactly one: joining it is "Join with only child".
    pub(crate) fn only_child(&self, id: &str) -> Option<String> {
        dj_core::edit::only_child(self.col.as_ref()?, id).map(String::from)
    }

    /// The reverse of a split: appends `id` to its parent, which keeps its id and title and
    /// grows by `id`'s frames. The same frames run with the same inputs, so no state changes:
    /// the parent takes `id`'s end hash, and `id`'s children move up to the parent.
    /// Opens the confirmation, which can leave a marker where the parent used to end.
    pub(crate) fn join_with_parent(&mut self, id: &str) {
        let title = self.col.as_ref().and_then(|c| c.segments.get(id)).map(|r| r.title().to_string());
        if let Some(t) = title {
            self.dlg.join = Some((id.to_string(), true, t));
        }
    }

    pub(crate) fn try_join(&mut self, id: &str, marker: Option<&str>) -> Result<()> {
        self.join_step(id, marker, true)
    }

    /// The run of only-children below `top`: its only child, that one's only child, and so on,
    /// down to the first segment with no children or several.
    pub(crate) fn only_child_run(&self, top: &str) -> Vec<String> {
        self.col.as_ref().map(|col| dj_core::edit::only_child_run(col, top)).unwrap_or_default()
    }

    /// Joins the whole run of only-children below `top` into it, as one undo step. With
    /// `markers`, an event with each joined segment's title marks where it began.
    pub(crate) fn join_chain(&mut self, top: &str, markers: bool) -> Result<()> {
        let run = self.only_child_run(top);
        let Some(last) = run.last() else { return Err(anyhow!(t::THIS_SEGMENT_HAS_NO_ONLY)) };
        let col = self.col.as_ref().ok_or_else(|| anyhow!(t::NO_PROJECT))?;
        let kids: Vec<String> = col.children(Some(last)).into_iter().map(String::from).collect();
        let titles: Vec<String> = run.iter().map(|id| col.segments[id].title().to_string()).collect();
        let mut ids: Vec<&str> = vec![top];
        ids.extend(run.iter().map(String::as_str));
        ids.extend(kids.iter().map(String::as_str));
        if !self.remember(t::JOIN_CHAIN_TITLE, &ids) {
            return Ok(());
        }
        for (id, title) in run.iter().zip(&titles) {
            self.join_step(id, markers.then_some(title.as_str()), false)?;
        }
        let n = run.len();
        self.info(format!("Joined {n} segment{} into \"{}\".", if n == 1 { "" } else { "s" }, col_title(self.col.as_ref(), top)));
        Ok(())
    }

    /// One join of `id` into its parent; `undo` records it as its own undo step.
    pub(crate) fn join_step(&mut self, id: &str, marker: Option<&str>, undo: bool) -> Result<()> {
        let col = self.col.as_ref().ok_or_else(|| anyhow!(t::ONLY_A_SEGMENT_WHOSE_PARENT))?;
        let join = dj_core::edit::Join::plan(col, id, marker)?;
        if undo && !self.remember(t::JOIN_WITH_PARENT_TITLE, &join.ids()) {
            return Ok(());
        }
        let (pid, pf, kids) = (join.parent.clone(), join.at, join.children.clone());
        let here = if self.selected.as_deref() == Some(id) { self.pb.as_ref().and_then(|b| b.shown()).map(|f| f + pf) } else { None };
        join.apply(self.col.as_mut().unwrap());
        for k in &kids {
            self.edited.insert(k.clone());
        }
        self.edited.insert(pid.clone());
        self.edited.insert(id.to_string());
        if self.side.hoist.as_deref() == Some(id) {
            self.side.hoist = Some(pid.clone());
        }
        self.roll.invalidate();
        self.info(format!("Joined into its parent at frame {pf}."));
        if self.selected.as_deref() == Some(id) || self.selected.as_deref() == Some(pid.as_str()) {
            self.select(&pid);
            if let Some(f) = here {
                self.seek(f);
                self.roll.follow_to(f);
            }
        }
        Ok(())
    }

    /// Deletes `id` and everything below it (`ids`, from `subtree`), as one undo step.
    pub(crate) fn delete_nodes(&mut self, id: &str, ids: Vec<String>) {
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        if !self.remember(t::DELETE, &refs) {
            return;
        }
        let Some(col) = &mut self.col else { return };
        let parent = col.segments.get(id).and_then(|r| r.parent().map(String::from));
        for i in &ids {
            col.segments.remove(i);
            self.edited.insert(i.clone());
            self.side.closed.remove(i);
        }
        if self.side.hoist.as_ref().is_some_and(|h| ids.contains(h)) {
            self.side.hoist = None;
        }
        self.roll.invalidate();
        let n = ids.len();
        // If the shown segment went, show its parent instead.
        if self.selected.as_ref().is_some_and(|s| ids.contains(s)) {
            { self.end_pass(); self.pb = None; }
            self.texture = None;
            self.selected = None;
            if let Some(p) = parent {
                self.select(&p);
            }
        }
        self.info(format!("Deleted {n} segment{}. Save to remove the files, or undo.", if n == 1 { "" } else { "s" }));
    }

    /// Gives each of `ids` the parent `to` (none: a root starting from power-on). They now
    /// start from another state, so what was recorded from their start on no longer holds:
    /// their hashes go and they, and everything below, turn dirty. A save file or snapshot
    /// only belongs to a root, so a segment that gets a parent drops its own. No undo step.
    pub(crate) fn set_parent(&mut self, ids: &[String], to: Option<&str>) {
        let Some(col) = &mut self.col else { return };
        for id in dj_core::edit::reparent(col, ids, to) {
            self.dirty_from.insert(id.clone(), 0);
            self.edited.insert(id);
        }
        if let Some(p) = to {
            self.side.closed.remove(p);
        }
        self.roll.invalidate();
        self.coverage_stale();
        // The shown segment starts from somewhere else now if it is one of them or below one.
        if let Some(sel) = self.selected.clone() {
            let moved = self.col.as_ref().and_then(|c| c.chain(&sel).ok()).is_some_and(|ch| ch.iter().any(|c| ids.iter().any(|i| i == c)));
            if moved {
                let here = self.playhead().unwrap_or(0);
                self.select(&sel);
                self.seek(here);
                self.roll.follow_to(here);
            }
        }
    }

    /// Move to…: `id` (and everything below it) goes under `to`, or becomes a root.
    pub(crate) fn move_node(&mut self, id: &str, to: Option<&str>) {
        let Some(col) = &self.col else { return };
        if to.is_some_and(|t| col.subtree(id).contains(&t)) {
            self.info(t::A_SEGMENT_CAN_T_MOVE);
            return;
        }
        let had_start = col.segments.get(id).is_some_and(|r| r.get("sram").is_some() || r.get("snapshot").is_some());
        let below = col.subtree(id).len() - 1;
        let dest = to.map(|t| format!("under \"{}\"", col_title(Some(col), t))).unwrap_or_else(|| t::TO_A_ROOT_SEGMENT_STARTING.to_string());
        if !self.remember(t::MOVE, &[id]) {
            return;
        }
        self.set_parent(&[id.to_string()], to);
        let mut msg = format!("Moved {dest}. It{} must be played again to record new hashes", if below > 0 { format!(" and the {below} segment{} below it", if below == 1 { "" } else { "s" }) } else { String::new() });
        msg.push('.');
        if had_start && to.is_some() {
            msg.push_str(t::ITS_SAVE_FILE_OR_SNAPSHOT);
        }
        self.info(msg);
    }

    /// The Move to… window: pick the new parent from every segment not below this one.
    pub(crate) fn move_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some((id, mut filter)) = self.dlg.move_to.take() else { return };
        let Some(col) = self.col.as_ref().filter(|c| c.segments.contains_key(&id)) else { return };
        let r = &col.segments[&id];
        let title = r.title().to_string();
        let parent = r.parent().map(String::from);
        let below: HashSet<&str> = col.subtree(&id).into_iter().collect();
        // Every other segment as "Root › A › B", in tree order.
        let mut targets: Vec<(String, String)> = vec![];
        let mut stack: Vec<(&str, String)> = col.children(None).into_iter().rev().map(|k| (k, String::new())).collect();
        while let Some((k, pre)) = stack.pop() {
            if below.contains(k) {
                continue;
            }
            let path = if pre.is_empty() { col.segments[k].title().to_string() } else { format!("{pre} › {}", col.segments[k].title()) };
            for c in col.children(Some(k)).into_iter().rev() {
                stack.push((c, path.clone()));
            }
            targets.push((k.to_string(), path));
        }
        let needle = filter.trim().to_lowercase();
        let mut open = true;
        let mut pick: Option<Option<String>> = None;
        let mut cancel = false;
        egui::Window::new(t::MOVE_SEGMENT_TITLE).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.label(RichText::new(format!("Move \"{title}\" and what is below it to:")).strong());
            ui.label(RichText::new(t::IT_THEN_STARTS_WHERE_THE).weak());
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text(t::FILTER_BY_TITLE).desired_width(380.0)).request_focus();
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.set_min_width(380.0);
                if parent.is_some() && needle.is_empty() && ui.selectable_label(false, RichText::new(t::NO_PARENT_A_ROOT_SEGMENT).italics()).clicked() {
                    pick = Some(None);
                }
                for (k, path) in &targets {
                    if !needle.is_empty() && !path.to_lowercase().contains(&needle) {
                        continue;
                    }
                    let here = parent.as_deref() == Some(k.as_str());
                    let label = if here { format!("{path}  (current parent)") } else { path.clone() };
                    if ui.add_enabled(!here, egui::Button::selectable(false, label)).clicked() {
                        pick = Some(Some(k.clone()));
                    }
                }
            });
            ui.add_space(4.0);
            if ui.button(t::CANCEL).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        });
        match pick {
            Some(to) => self.move_node(&id, to.as_deref()),
            None if cancel || !open => {}
            None => self.dlg.move_to = Some((id, filter)),
        }
    }

    /// Delete, keep children: `id` goes and its children move up to its parent (or become
    /// roots), as one undo step.
    pub(crate) fn delete_keep_children(&mut self, id: &str) {
        let Some(col) = &self.col else { return };
        let Some(r) = col.segments.get(id) else { return };
        let parent = r.parent().map(String::from);
        let kids: Vec<String> = col.children(Some(id)).into_iter().map(String::from).collect();
        let mut ids: Vec<&str> = vec![id];
        ids.extend(kids.iter().map(String::as_str));
        if !self.remember(t::DELETE_KEEP_CHILDREN, &ids) {
            return;
        }
        let was_shown = self.selected.as_deref() == Some(id);
        if let Some(col) = &mut self.col {
            col.segments.remove(id);
        }
        self.edited.insert(id.to_string());
        self.side.closed.remove(id);
        if self.side.hoist.as_deref() == Some(id) {
            self.side.hoist = parent.clone();
        }
        if was_shown {
            self.end_pass();
            self.pb = None;
            self.texture = None;
            self.selected = None;
        }
        self.set_parent(&kids, parent.as_deref());
        if was_shown {
            if let Some(next) = parent.as_ref().or(kids.first()) {
                self.select(&next.clone());
            }
        }
        let n = kids.len();
        let to = if parent.is_some() { t::MOVED_UP_TO_ITS_PARENT } else { t::ARE_NOW_ROOT_SEGMENTS_STARTING };
        self.info(format!("Deleted; its {n} child{} {to} and must be played again to record new hashes.", if n == 1 { "" } else { "ren" }));
    }

    pub(crate) fn new_id() -> String {
        dj_core::edit::new_id()
    }

    /// A new empty root segment: a cold boot with no parent (formerly a "trunk").
    pub(crate) fn new_root(&mut self) {
        if self.col.is_none() {
            return;
        }
        let id = Self::new_id();
        self.remember(t::NEW_ROOT_SEGMENT, &[&id]);
        let Some(col) = &mut self.col else { return };
        let r = dj_core::format::Segment::new(&id, None, t::NEW_ROOT_SEGMENT, 600);
        col.segments.insert(id.clone(), r);
        self.edited.insert(id.clone());
        self.side.hoist = None;
        self.info(t::ADDED_A_600_FRAME_ROOT);
        self.select(&id);
        self.open_node_dialog(&id);
    }

    /// A new root segment that starts where the playhead is: the state after the frame
    /// shown, as a snapshot blob, with the buttons and sticks held there and the devices
    /// plugged in on its frame 0 (`dj_core::edit::carried_lines`). The same as
    /// `dj new --from SEGMENT --at FRAME`.
    pub(crate) fn new_root_here(&mut self) {
        // The warning first, unless the project says its game may be shared or this person
        // asked not to see it again.
        let warn = self.col.as_ref().is_some_and(|c| c.warns_about_snapshots() && c.load_local().ok().and_then(|l| l.gui).and_then(|g| g.hide_snapshot_warning) != Some(true));
        if warn && self.pb.is_some() {
            self.playing = false;
            self.dlg.snapshot_warning = Some(false);
        } else {
            self.make_root_here();
        }
    }

    /// `new_root_here` once the warning is answered.
    pub(crate) fn make_root_here(&mut self) {
        if let Err(e) = self.try_new_root_here() {
            self.error(e);
        }
    }

    fn try_new_root_here(&mut self) -> Result<()> {
        let pb = self.pb.as_ref().ok_or_else(|| anyhow!(t::SELECT_A_SEGMENT_FIRST))?;
        let src = pb.id.clone();
        // The playhead shows frame f - 1: the new root starts in the state that frame left,
        // the start of frame f (as a split goes right after the frame shown).
        let f = pb.shown().map_or(0, |s| s + 1);
        self.playing = false;
        if let Some(shown) = f.checked_sub(1) {
            self.seek(shown);
        }
        if self.job.is_some() || self.pb.as_ref().is_none_or(|p| p.ran != f) {
            return Err(anyhow!(t::STILL_GETTING_TO_THE_FRAME));
        }
        let (Some(col), Some(s)) = (&mut self.col, &mut self.session) else { return Ok(()) };
        let state = s.snapshot()?;
        let start = s.state_hash(col)?;
        let chain = col.chain(&src)?;
        let before: u64 = chain[..chain.len() - 1].iter().map(|c| col.segments[*c].frames().unwrap_or(0)).sum();
        let at = dj_core::player::root_start_frame(&col.segments[chain[0]]) + before + f;
        let lines = dj_core::edit::carried_lines(col, &src, f)?;
        let title = format!("{} from frame {f}", col.segments[&src].title());
        let id = Self::new_id();
        // The blob goes into blobs/ now, as Properties does with a chosen file; the segment
        // is unsaved like any other new one.
        let name = dj_core::project::blob_name(&format!("{} frame {f}", col.segments[&src].title()));
        let blob = col.write_blob(&state, "snapshot", &name).map_err(|e| anyhow!("writing the snapshot into blobs/: {e:#}"))?;
        let mut r = dj_core::edit::root_from_blobs(&id, &title, 600, Some(&blob), None, at, &lines)?;
        // The core is in that state now, so its hash is where the root starts.
        r.set("start-hash", &start);
        if !self.remember(t::NEW_ROOT_SEGMENT_FROM_HERE, &[&id]) {
            return Ok(());
        }
        let Some(col) = &mut self.col else { return Ok(()) };
        col.segments.insert(id.clone(), r);
        self.edited.insert(id.clone());
        self.side.hoist = None;
        self.info(format!("Added a root segment that starts {at} frames after power-on, from a snapshot of {} bytes in blobs/ ({name}).", state.len()));
        self.select(&id);
        Ok(())
    }

    /// The game's save RAM as it is after the frame shown, with that frame's number after
    /// it (the frame a root made from it would start at) and the segment's title.
    fn save_ram_here(&mut self) -> Result<(Vec<u8>, u64, String)> {
        let pb = self.pb.as_ref().ok_or_else(|| anyhow!(t::SELECT_A_SEGMENT_FIRST))?;
        let src = pb.id.clone();
        let f = pb.shown().map_or(0, |s| s + 1);
        self.playing = false;
        if let Some(shown) = f.checked_sub(1) {
            self.seek(shown);
        }
        if self.job.is_some() || self.pb.as_ref().is_none_or(|p| p.ran != f) {
            return Err(anyhow!(t::STILL_GETTING_TO_THE_FRAME));
        }
        let (Some(col), Some(s)) = (&self.col, &self.session) else { return Err(anyhow!(t::SELECT_A_SEGMENT_FIRST)) };
        Ok((s.save_ram()?, f, col.segments[&src].title().to_string()))
    }

    /// Emulation > Export save RAM: the save RAM after the frame shown, to a file.
    pub(crate) fn export_save_ram(&mut self) {
        let res = (|| -> Result<()> {
            let (data, f, title) = self.save_ram_here()?;
            let name = format!("{}.srm", dj_core::project::blob_name(&format!("{title} frame {f}")));
            let Some(path) = rfd::FileDialog::new().set_title(t::EXPORT_SAVE_RAM).set_file_name(name).add_filter("Save file", &["srm", "sav"]).save_file() else { return Ok(()) };
            std::fs::write(&path, &data).map_err(|e| anyhow!("writing {}: {e}", path.display()))?;
            self.info(format!("Wrote the save RAM after frame {} ({} bytes) to {}.", f.saturating_sub(1), data.len(), path.display()));
            Ok(())
        })();
        if let Err(e) = res {
            self.error(e);
        }
    }

    /// Emulation > New root segment from this save: a root that powers on with the save RAM
    /// as it is after the frame shown. No snapshot, so nothing of the game's memory but its
    /// save is copied.
    pub(crate) fn new_root_from_save(&mut self) {
        let res = (|| -> Result<()> {
            let (data, f, title) = self.save_ram_here()?;
            let Some(col) = &self.col else { return Ok(()) };
            let name = dj_core::project::blob_name(&format!("{title} frame {f}"));
            let blob = col.write_blob(&data, "sram", &name).map_err(|e| anyhow!("writing the save file into blobs/: {e:#}"))?;
            let id = Self::new_id();
            let r = dj_core::edit::root_from_blobs(&id, &format!("{title} save at frame {f}"), 600, None, Some(&blob), 0, &[])?;
            if !self.remember(t::NEW_ROOT_SEGMENT_FROM_THIS_SAVE, &[&id]) {
                return Ok(());
            }
            let Some(col) = &mut self.col else { return Ok(()) };
            col.segments.insert(id.clone(), r);
            self.edited.insert(id.clone());
            self.side.hoist = None;
            self.info(format!("Added a root segment that powers on with the save RAM after frame {} ({} bytes, {name} in blobs/).", f.saturating_sub(1), data.len()));
            self.select(&id);
            Ok(())
        })();
        if let Err(e) = res {
            self.error(e);
        }
    }

    /// Duplicate: at once for a segment with no children, otherwise ask whether to copy them.
    pub(crate) fn ask_duplicate(&mut self, id: &str) {
        let has_kids = self.col.as_ref().is_some_and(|c| !c.children(Some(id)).is_empty());
        if has_kids {
            self.dlg.dup = Some(id.to_string());
        } else {
            self.duplicate(id, false);
        }
    }

    /// A copy of `id` beside it (same parent), with a new id and "(copy)" after the title,
    /// and with `children`, a copy of everything below it too. The same lines from the same
    /// start play the same, so the copies keep the originals' hashes and start clean.
    pub(crate) fn duplicate(&mut self, id: &str, children: bool) {
        let Some(col) = self.col.as_ref() else { return };
        if !col.segments.contains_key(id) {
            return;
        }
        let copies = dj_core::edit::duplicate(col, id, children);
        let ids: Vec<String> = copies.iter().map(|r| r.get("id").unwrap_or_default().to_string()).collect();
        let new = ids[0].clone();
        let new_ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        if !self.remember(t::DUPLICATE, &new_ids) {
            return;
        }
        let Some(col) = &mut self.col else { return };
        for r in copies {
            let rid = r.get("id").unwrap_or_default().to_string();
            col.segments.insert(rid.clone(), r);
            self.edited.insert(rid);
        }
        if let Some(p) = col.segments[&new].parent().map(String::from) {
            self.side.closed.remove(&p);
        }
        let n = ids.len();
        self.info(if n == 1 {
            t::DUPLICATED_THE_COPY_HAS_THE.to_string()
        } else {
            format!("Duplicated {n} segments: the copy and the {} below it, with the same inputs and hashes.", n - 1)
        });
        self.select(&new);
    }

    /// Adds an empty child segment that starts where `parent` ends, and selects it.
    pub(crate) fn new_child(&mut self, parent: &str) {
        let id = Self::new_id();
        self.remember(t::NEW_SEGMENT, &[&id]);
        let Some(col) = &mut self.col else { return };
        let r = dj_core::format::Segment::new(&id, Some(parent), t::NEW_SEGMENT, 600);
        col.segments.insert(id.clone(), r);
        self.edited.insert(id.clone());
        self.side.closed.remove(parent);
        self.info(t::ADDED_A_600_FRAME_SEGMENT);
        self.select(&id);
        self.open_node_dialog(&id);
    }

    /// Splits the selected segment at the playhead: frames before it stay in this segment,
    /// the rest move to a new child that inherits this segment's children. With `branch`,
    /// also adds an empty sibling of that child, so a second path starts at the playhead.
    pub(crate) fn split_here(&mut self, branch: bool) {
        if let Err(e) = self.try_split(branch) {
            self.error(e);
        }
    }

    pub(crate) fn try_split(&mut self, branch: bool) -> Result<()> {
        let pb = self.pb.as_ref().ok_or_else(|| anyhow!(t::SELECT_A_SEGMENT_FIRST))?;
        let id = pb.id.clone();
        // The playhead shows frame f; the split goes right after it, so frame f stays upstream.
        let f = pb.shown().unwrap_or(0) + 1;
        if f >= pb.frames {
            if branch {
                self.new_child(&id);
                return Ok(());
            }
            return Err(anyhow!(t::THE_PLAYHEAD_IS_ON_THE));
        }
        self.playing = false;
        // State hash at the start of frame f: run exactly f frames.
        self.seek(f - 1);
        let (Some(col), Some(s)) = (&mut self.col, &mut self.session) else { return Ok(()) };
        let h = s.state_hash(col)?;
        let up_id = Self::new_id();
        let b = Self::new_id();
        {
            let mut ids = vec![id.as_str(), up_id.as_str()];
            if branch {
                ids.push(b.as_str());
            }
            if !self.remember(if branch { t::BRANCH } else { t::SPLIT }, &ids) {
                return Ok(());
            }
        }
        let (Some(col), Some(_)) = (&mut self.col, &mut self.session) else { return Ok(()) };
        // The cut gets a fresh state hash. The second half keeps the segment's id, children and
        // old end hash, so it and everything below are assumed clean.
        if dj_core::edit::split(col, &id, f, &h, &up_id)? {
            self.message = Some((format!("Note: the recorded checkpoint at frame {f} does not match this playback"), true));
        }
        self.edited.insert(id.clone());
        self.edited.insert(up_id.clone());
        self.roll.invalidate();
        if branch {
            let r = dj_core::format::Segment::new(&b, Some(&up_id), t::NEW_BRANCH, 600);
            col.segments.insert(b.clone(), r);
            self.edited.insert(b.clone());
            self.info(format!("Split at frame {f}: the first {f} frames are a new parent segment, and a new branch starts beside the rest."));
            self.select(&b);
            self.open_node_dialog(&b);
        } else {
            self.info(format!("Split at frame {f}: the first {f} frames are now a new parent segment."));
            self.select(&up_id);
            self.seek(f - 1);
        }
        Ok(())
    }

    /// Whether the segment shown has frames after the playhead to cut (not while recording,
    /// which sets the length itself).
    pub(crate) fn can_trim(&self) -> bool {
        !self.rec.recording && self.pb.as_ref().is_some_and(|p| p.shown().unwrap_or(0) + 1 < p.frames)
    }

    /// What a trim of `id` to its first `keep` frames takes with it: the lines that change
    /// state from frame `keep` on, the events and screenshots there, and the segment's
    /// children, which would start somewhere else.
    pub(crate) fn trim_losses(&self, id: &str, keep: u64) -> (usize, usize, usize) {
        let Some(col) = &self.col else { return (0, 0, 0) };
        let Some(r) = col.segments.get(id) else { return (0, 0, 0) };
        let after = r.lines.iter().filter(|l| l.frame >= keep);
        let inputs = after.clone().filter(|l| l.command.changes_state()).count();
        (inputs, after.count() - inputs, col.children(Some(id)).len())
    }

    /// Edit > Trim to playhead: ends the segment shown on the frame shown. Asks first when
    /// that removes lines or the segment has children.
    pub(crate) fn trim_here(&mut self) {
        let Some(pb) = &self.pb else { return };
        let (id, keep) = (pb.id.clone(), self.playhead().unwrap_or(0) + 1);
        if keep >= pb.frames {
            return;
        }
        self.playing = false;
        if self.trim_losses(&id, keep) == (0, 0, 0) {
            self.trim(&id, keep);
        } else {
            self.dlg.trim = Some((id, keep));
        }
    }

    /// Cuts `id` back to its first `keep` frames, with the lines from there on.
    pub(crate) fn trim(&mut self, id: &str, keep: u64) {
        if let Err(e) = self.try_trim(id, keep) {
            self.error(e);
        }
    }

    fn try_trim(&mut self, id: &str, keep: u64) -> Result<()> {
        let old = self.col.as_ref().and_then(|c| c.segments.get(id)).ok_or_else(|| anyhow!(t::SEGMENT_IS_GONE))?.frames()?;
        if keep == 0 || keep >= old {
            return Ok(());
        }
        if !self.remember(t::TRIM_TITLE, &[id]) {
            return Ok(());
        }
        let Some(col) = &mut self.col else { return Ok(()) };
        col.segments.get_mut(id).ok_or_else(|| anyhow!(t::SEGMENT_IS_GONE))?.truncate_at(keep)?;
        self.invalidate_from(id, keep);
        if self.selected.as_deref() == Some(id) {
            self.select(id);
            self.seek(keep - 1);
        }
        self.roll.invalidate();
        self.info(format!("Trimmed to {keep} frames: {} cut from the end.", old - keep));
        Ok(())
    }

    pub(crate) fn open_node_dialog(&mut self, id: &str) {
        let Some(col) = &self.col else { return };
        let r = &col.segments[id];
        self.dlg.node = Some(NodeDialog {
            id: id.to_string(),
            title: r.title().to_string(),
            frames: r.frames().unwrap_or(0),
            tags: r.get("tags").unwrap_or_default().to_string(),
            root: r.parent().is_none(),
            sram: StartFile::of(col, r, "sram"),
            snapshot: StartFile::of(col, r, "snapshot"),
            blobs: crate::BlobChoice::all(col),
        });
    }

    pub(crate) fn apply_node_dialog(&mut self, d: &NodeDialog) -> Result<()> {
        let Some(col) = &mut self.col else { return Ok(()) };
        let r = col.segments.get_mut(&d.id).ok_or_else(|| anyhow!(t::SEGMENT_IS_GONE))?;
        let old_frames = r.frames()?;
        if let Some(last) = r.lines.last() {
            if d.frames <= last.frame {
                return Err(anyhow!("frame {} has lines; delete them first or keep at least {} frames", last.frame, last.frame + 1));
            }
        }
        if d.frames == 0 {
            return Err(anyhow!(t::A_SEGMENT_NEEDS_AT_LEAST));
        }
        // What a root segment starts from: a picked file becomes a blob on Apply.
        let starts = [("snapshot", &d.snapshot), ("sram", &d.sram)];
        let changed: Vec<(&str, &StartFile, Option<String>)> =
            starts.iter().filter(|_| d.root).map(|(f, sf)| (*f, *sf, sf.blob_after())).filter(|(f, _, b)| b.as_deref() != r.get(f)).collect();
        let start_changed = !changed.is_empty();
        let mut seen = HashSet::new();
        let tags = d.tags.split_whitespace().filter(|t| seen.insert(t.to_lowercase())).collect::<Vec<_>>().join(" ");
        let tags_changed = tags != r.get("tags").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        // A new name for a blob that stays: its file is renamed now. No segment changes
        // (segments name the content's hash), so it is not an edit and has no undo.
        let renames: Vec<(&str, String, String)> = starts.iter().filter(|(_, sf)| d.root && sf.pick.is_none() && sf.name != sf.was).filter_map(|(f, sf)| Some((*f, sf.blob.clone()?, sf.name.clone()))).collect();
        let unchanged = d.title.trim() == r.title() && d.frames == old_frames && !start_changed && !tags_changed;
        for (field, blob, name) in &renames {
            let stem = col.rename_blob(blob, field, name)?;
            self.message = Some((format!("Renamed the file in blobs/ to {stem}.{}.", dj_core::project::blob_ext(field)), false));
        }
        if unchanged {
            return Ok(());
        }
        if !self.remember(t::SEGMENT_PROPERTIES_TITLE, &[&d.id]) {
            return Ok(());
        }
        let Some(col) = &mut self.col else { return Ok(()) };
        for (field, sf, _) in &changed {
            if let Some((path, data)) = &sf.pick {
                col.write_blob(data, field, &sf.name).map_err(|e| anyhow!("copying {} into blobs/: {e:#}", path.display()))?;
            }
        }
        let r = col.segments.get_mut(&d.id).ok_or_else(|| anyhow!(t::SEGMENT_IS_GONE))?;
        r.set("title", d.title.trim());
        if tags_changed {
            // Tags change no state: nothing to replay.
            if tags.is_empty() {
                r.remove_all("tags");
            } else {
                r.set("tags", &tags);
            }
        }
        self.edited.insert(d.id.clone());
        if start_changed {
            // A new start state: nothing recorded for this segment holds any more, from its
            // start hash on, and everything below turns dirty.
            for (field, _, blob) in &changed {
                match blob {
                    Some(b) => r.set(field, b),
                    None => r.remove_all(field),
                }
                // How long after power-on another snapshot was taken isn't known here.
                if *field == "snapshot" {
                    r.remove_all("start-frame");
                }
            }
            r.remove_all("start-hash");
            r.remove_all("checkpoint");
            r.remove_all("end-hash");
            let e = self.dirty_from.entry(d.id.clone()).or_insert(0);
            *e = 0;
            self.roll.invalidate();
            self.coverage_stale();
            if self.selected.as_deref() == Some(d.id.as_str()) {
                self.select(&d.id.clone());
            }
            let what: Vec<&str> = changed.iter().map(|(f, _, b)| match (*f, b.is_some()) {
                ("sram", true) => t::SAVE_FILE_SET,
                ("sram", false) => t::SAVE_FILE_CLEARED,
                (_, true) => t::SNAPSHOT_SET,
                (_, false) => t::SNAPSHOT_CLEARED,
            }).collect();
            let what = what.join(", ");
            let what = what[..1].to_uppercase() + &what[1..];
            self.info(format!("{what}: the segment starts differently now. It and everything below need playing again."));
            if d.frames == old_frames {
                return Ok(());
            }
            let Some(col) = &mut self.col else { return Ok(()) };
            let r = col.segments.get_mut(&d.id).ok_or_else(|| anyhow!(t::SEGMENT_IS_GONE))?;
            r.set("frames", &d.frames.to_string());
            self.roll.invalidate();
            if self.selected.as_deref() == Some(d.id.as_str()) {
                self.select(&d.id.clone());
            }
            return Ok(());
        }
        if d.frames != old_frames {
            r.set("frames", &d.frames.to_string());
            self.invalidate_from(&d.id.clone(), d.frames.min(old_frames));
            if self.selected.as_deref() == Some(d.id.as_str()) {
                let cur = self.pb.as_ref().and_then(|p| p.shown()).unwrap_or(0);
                self.select(&d.id.clone());
                self.seek(cur.min(d.frames - 1));
            }
        }
        self.roll.invalidate();
        Ok(())
    }
}
