//! Recording inputs from the keyboard into the piano roll (docs/gui.md#recording):
//! the Record dropdown's options and writing a frame's input. The keys are in keys.rs.

use anyhow::Result;
use dj_core::project::RecordLocal;
use dj_core::controls::control_name;
use dj_core::format::{direction, direction_of, is_binary, Command, InputKey, Segment, DEVICE_ANALOG, DEVICE_JOYPAD};
use std::collections::BTreeSet;

/// Joypad buttons in the order the mapping dialog lists them (libretro ids).
pub const BUTTONS: [u32; 16] = [4, 5, 6, 7, 8, 0, 9, 1, 2, 3, 10, 11, 12, 13, 14, 15];

/// The stick directions a key can play, after the buttons: the left stick's X- (left), X+,
/// Y- (up) and Y+, then the right stick's. A key pushes the stick all the way.
pub const STICKS: [u32; 8] = [16, 17, 18, 19, 20, 21, 22, 23];

/// The input a bindable control (a button id of `BUTTONS`, or one of `STICKS`) is on
/// controller `port`.
pub fn control_key(id: u32, port: u32) -> InputKey {
    if id < 16 {
        return InputKey { port, device: DEVICE_JOYPAD, index: 0, id };
    }
    let d = id - 16;
    direction(InputKey { port, device: DEVICE_ANALOG, index: d / 4, id: (d / 2) % 2 }, d % 2 == 1)
}

/// The inverse of `control_key`, whatever the port.
pub fn control_id(key: InputKey) -> Option<u32> {
    match direction_of(key) {
        Some((axis, positive)) => Some(16 + axis.index * 4 + axis.id * 2 + positive as u32),
        None => (key.device == DEVICE_JOYPAD && key.index == 0 && key.id < 16).then_some(key.id),
    }
}

pub fn button_name(id: u32) -> String {
    control_name(control_key(id, 0)).unwrap_or_else(|| "?".into())
}

/// The options in the Record button's dropdown.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Off: real time (Space is play/pause). On: Space commits one frame at a time.
    pub frame_by_frame: bool,
    /// Rewind clears the input on each frame it leaves (Shift+rewind does the opposite).
    pub rewind_clears: bool,
    /// Each recorded frame clears every controller's input first. Off: held buttons are
    /// only added, nothing is released.
    pub overwrite: bool,
    /// Recording past the last frame makes the segment longer. Off: it pauses there.
    pub extend: bool,
    /// The controller the bindings drive, 0-based.
    pub port: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { frame_by_frame: false, rewind_clears: false, overwrite: true, extend: false, port: 0 }
    }
}

impl Settings {
    pub fn from_local(r: Option<&RecordLocal>) -> Settings {
        let d = Settings::default();
        let Some(r) = r else { return d };
        Settings {
            frame_by_frame: r.frame_by_frame.unwrap_or(d.frame_by_frame),
            rewind_clears: r.rewind_clears.unwrap_or(d.rewind_clears),
            overwrite: r.overwrite.unwrap_or(d.overwrite),
            extend: r.extend.unwrap_or(d.extend),
            port: r.port.unwrap_or(d.port),
        }
    }

    pub fn to_local(&self) -> RecordLocal {
        RecordLocal { frame_by_frame: Some(self.frame_by_frame), rewind_clears: Some(self.rewind_clears), overwrite: Some(self.overwrite), extend: Some(self.extend), port: Some(self.port) }
    }
}

/// Every on/off input any line of `r` sets, with both directions of the stick axes in
/// `sticks` (stick, axis) that it sets.
fn binary_keys(r: &Segment, sticks: &BTreeSet<(u32, u32)>) -> BTreeSet<InputKey> {
    r.lines
        .iter()
        .flat_map(|l| match l.command {
            Command::Input { key, .. } if is_binary(key) => vec![key],
            Command::Input { key, .. } if key.device == DEVICE_ANALOG && sticks.contains(&(key.index, key.id)) => vec![direction(key, false), direction(key, true)],
            _ => vec![],
        })
        .collect()
}

/// Writes frame `f` of `r`: the buttons in `chord` are held there. With `overwrite`, every
/// other on/off input (on every controller) is released on that frame; without it, nothing
/// is released. `sticks` are the stick axes keys play (`Bindings::stick_axes`): a
/// direction in `chord` pushes its stick all the way, and overwriting lets those sticks go
/// like buttons. A stick no key plays keeps its values. Returns whether anything changed.
pub fn write_frame(r: &mut Segment, f: u64, chord: &[InputKey], overwrite: bool, sticks: &BTreeSet<(u32, u32)>) -> Result<bool> {
    let mut keys: BTreeSet<InputKey> = chord.iter().copied().collect();
    if overwrite {
        keys.extend(binary_keys(r, sticks));
    }
    let mut edits = vec![];
    for key in keys {
        let mut spans = r.binary_spans(key);
        let want = chord.contains(&key);
        let at = spans.iter().position(|(a, b)| *a <= f && f < *b);
        match (want, at) {
            (true, None) => {
                spans.push((f, f + 1));
                edits.push((key, spans));
            }
            (false, Some(i)) => {
                let (a, b) = spans.remove(i);
                spans.extend([(a, f), (f + 1, b)].into_iter().filter(|(x, y)| y > x));
                edits.push((key, spans));
            }
            _ => {}
        }
    }
    let changed = !edits.is_empty();
    r.set_binary_spans_many(&edits)?;
    Ok(changed)
}

/// Releases every on/off input on frame `f`, and the sticks keys play.
pub fn clear_frame(r: &mut Segment, f: u64, sticks: &BTreeSet<(u32, u32)>) -> Result<bool> {
    write_frame(r, f, &[], true, sticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(id: u32) -> InputKey {
        InputKey { port: 0, device: DEVICE_JOYPAD, index: 0, id }
    }

    fn segment(spans: &[(InputKey, Vec<(u64, u64)>)]) -> Segment {
        let mut r = Segment::new("t", None, "t", 20);
        r.set_binary_spans_many(spans).unwrap();
        r
    }

    #[test]
    fn adds_a_press_and_merges() {
        let mut r = segment(&[(key(8), vec![(2, 5)])]);
        assert!(write_frame(&mut r, 5, &[key(8)], true, &none()).unwrap());
        assert_eq!(r.binary_spans(key(8)), vec![(2, 6)]);
        assert!(write_frame(&mut r, 9, &[key(8)], true, &none()).unwrap());
        assert_eq!(r.binary_spans(key(8)), vec![(2, 6), (9, 10)]);
        // Already held there: nothing to do.
        assert!(!write_frame(&mut r, 9, &[key(8)], true, &none()).unwrap());
    }

    #[test]
    fn overwrite_releases_everything_else() {
        let mut r = segment(&[(key(8), vec![(0, 10)]), (InputKey { port: 1, ..key(0) }, vec![(0, 20)])]);
        assert!(write_frame(&mut r, 4, &[key(4)], true, &none()).unwrap());
        assert_eq!(r.binary_spans(key(8)), vec![(0, 4), (5, 10)]);
        assert_eq!(r.binary_spans(InputKey { port: 1, ..key(0) }), vec![(0, 4), (5, 20)]);
        assert_eq!(r.binary_spans(key(4)), vec![(4, 5)]);
    }

    #[test]
    fn without_overwrite_only_adds() {
        let mut r = segment(&[(key(8), vec![(0, 10)])]);
        let p2b = InputKey { port: 1, ..key(0) };
        assert!(write_frame(&mut r, 4, &[p2b], false, &none()).unwrap());
        assert_eq!(r.binary_spans(key(8)), vec![(0, 10)]);
        assert_eq!(r.binary_spans(p2b), vec![(4, 5)]);
        assert!(!write_frame(&mut r, 6, &[], false, &none()).unwrap());
    }

    #[test]
    fn clear_at_the_edges() {
        let mut r = segment(&[(key(8), vec![(3, 4)])]);
        assert!(clear_frame(&mut r, 3, &none()).unwrap());
        assert!(r.binary_spans(key(8)).is_empty());
        assert!(!clear_frame(&mut r, 3, &none()).unwrap());
    }

    fn none() -> BTreeSet<(u32, u32)> {
        BTreeSet::new()
    }

    #[test]
    fn recording_a_stick_direction() {
        let y = InputKey { port: 0, device: DEVICE_ANALOG, index: 1, id: 1 };
        let x = InputKey { port: 0, device: DEVICE_ANALOG, index: 0, id: 0 };
        let up = direction(y, false);
        let sticks: BTreeSet<(u32, u32)> = [(1, 1)].into_iter().collect();
        let mut r = Segment::parse("dj-segment 1\nid: a\nparent: none\nframes: 20\n---\n0 P1 ANALOG LEFT X 5000\n").unwrap();
        // Held on frames 3 and 4: the stick goes all the way up, then back.
        assert!(write_frame(&mut r, 3, &[up], true, &sticks).unwrap());
        assert!(write_frame(&mut r, 4, &[up, key(8)], true, &sticks).unwrap());
        assert_eq!(r.values(y), vec![(3, -32767), (5, 0)]);
        // Recording over frame 4 with nothing held lets the stick go there, like a button,
        // and leaves the stick no key plays alone.
        assert!(write_frame(&mut r, 4, &[], true, &sticks).unwrap());
        assert_eq!(r.values(y), vec![(3, -32767), (4, 0)]);
        assert!(r.binary_spans(key(8)).is_empty());
        assert_eq!(r.values(x), vec![(0, 5000)]);
        // With no key on that stick, overwriting doesn't touch it.
        assert!(!write_frame(&mut r, 3, &[], true, &none()).unwrap());
        assert_eq!(r.values(y), vec![(3, -32767), (4, 0)]);
    }

}
