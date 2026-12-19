# The GUI

`dj-gui` is a desktop viewer and editor for projects, built with egui. It loads one
libretro core, shows the segment tree, plays and seeks with live video, and edits button
inputs on a piano roll. It is a prototype.

```sh
target/release/dj-gui examples/thwaite       # or File > Open project…
```

The ROM and core come from the project's `.local/local.toml` (written by the CLI's
`--rom` and `--core`), or set them with Emulation > Set ROM… and Set core…. Building is in
[install.md](install.md).

## The window

| Area | What it holds | Details |
| --- | --- | --- |
| Left sidebar | Tabs for **Segments**, **Markers** and **Functions**, with, in a project that tracks coverage ([coverage.md](coverage.md#turning-it-on)), the coverage map below them and its own tabs: **Hide**, **Combined**, **Coverage** and **Parity**. On the map, blue is unreachable code and data from [coverage.toml](config.md#coveragetoml); hovering a square shows each entry's `why`. The colour key sits under the map. With no symbol map, the Functions tab says how to add one and has **Add symbol map…** ([coverage.md](coverage.md#in-the-gui)). | Below, and [coverage.md](coverage.md#in-the-gui) |
| Top | The emulator picture, with the transport bar below it | [Transport](#transport) |
| Bottom | The piano roll and marker lane | [editing.md](editing.md#piano-roll) |
| Bottom edge | The status bar: messages on the left; the unsaved count, the core and the MCP state (off, or agent sessions running, following, sharing) on the right. Long seeks, loads and verifies show a progress bar there. | |

## Segments tab

The segment tree. Each segment has one dot for its status ([playback.md](playback.md#status)):

- **Green:** verified. Its recorded hashes hold, and this machine has played its current
  content in full, ending as recorded.
- **Gray ring:** needs play. Hover it for the reason (no end hash yet, its parent's end
  changed, a segment above it needs play first, or this machine hasn't played it in full)
  and what to do; anything under a segment that needs play needs play too.
- **Coral, with a !:** changed. Playing or verifying recorded an end hash that differs from
  the saved one (Save keeps it; undo takes it back), or the last full pass on this
  machine ended differently from what is recorded (play it to its end to record what it reaches
  now).

The header counts each. With the local database off (Project > Use the local database),
green means only that the recorded hashes hold.
Unsaved segments (edited here, or an agent's draft) are yellow italics until saved. A draft an agent session still has open is light blue: it is the agent's, so it is read-only here, Save leaves it a draft, and verifying and playing don't record into it. Right-click > **Take over** asks the session to let go (it closes the session at its next call, keeping the draft), and the draft becomes yours to edit and save.
Segment files changed by other tools (an agent saving a draft, `dj verify`, an editor) are
picked up within a second; one
with unsaved edits here keeps them, with a warning, since saving would overwrite the file. "+N" after a segment's length is how many
instructions only that segment runs.

With MCP > Enable MCP on, drafts written by an AI agent ([mcp.md](mcp.md#drafts)) appear
as unsaved segments, marked `agent` (and the session that has them open). Like any unsaved
segment they don't count towards coverage until saved, though the Functions tab shows what
they add. File > Save moves them into `segments/` with any edits you made, except drafts
still open in an agent session; Delete removes one (its file goes when you save). Right-click
a draft that is open in a session to follow it.

- Click a segment to go to it; double-click to play it. Right-click for the [segment editing menu](editing.md#segment-editing) and **Verify this and below**.
- The filter box at the top matches titles, id prefixes and tags, and shows each match with the path down to it (the path is dimmed). `#tag` matches only segments with exactly that tag. The **#** button beside it lists every tag with its count (click one to filter by it) and has **Show what's below the matches**, which also shows every segment below each match. Right-click a tagged segment for **Filter by tag**. Tags are set in a segment's Properties (space-separated, any segment, roots included).
- Indentation only steps in where a segment has more than one child. An only child stays in its parent's column, joined to it by a short line, so a long chain stays one column however deep it goes. The third icon (a stepped tree) switches to indenting every level, which reads better for small trees. The two icons before it collapse or expand every segment; Collapse all keeps the focused segment open.
- **Sticky segments**: the tree remembers the deepest segment you've been in. Going back up its chain highlights the chain above the selection, and the segments below it that lead back to the deepest one are highlighted faintly with faded titles. Next and the end button follow those even where a segment has several children. Selecting a segment off that chain starts a new one.
- **+ New root segment** below the tree, or right-click on its empty space, adds a segment with no parent ([editing.md](editing.md#segment-editing)). Edit > **New root segment from here** adds one that starts at the playhead, from a snapshot.
- Right-click > **Focus here** shows only that segment and what is below it. A breadcrumb bar above the filter shows the path to it (long paths fold the middle into a "… N" menu); click any crumb to focus there, or **All** for the whole tree. The filter searches inside the focused part only.

## Markers tab

Every event in the project alphabetically, then RAM writes, resets, device changes and RNG
lines, each with its frame and segment (and the parent when another segment has the same
title). The filter matches marker text and segment titles. Clicking a row goes to that
segment and frame, so a marker can do the job of a tiny segment that only exists to name a
moment. Checkpoints and screenshots aren't listed, since they have no names. While the tree
is focused (**Focus here**), the tab lists only the markers in the focused segment and
below it, and says so above the list.

## Transport

Below the picture, left to right:

- **⏮** (start) goes to frame 0; pressed again at frame 0, it goes back to the last frame of the parent segment (off at the start of a root segment). **◀●** goes to the previous marker in this segment.
- Step back, play/pause (Space), step forward. The left and right arrow keys step too; Home and End go to the first and last frame. Stepping back from frame 0 goes to the parent's last frame, and stepping forward from the last frame into the segment the piano roll shows next ([neighbours](editing.md#piano-roll)).
- **●▶** goes to the next marker in this segment. Both marker buttons are off when there is no marker that way.
- **⏭** (end) goes to the last frame; pressed again at the end, it goes on into a child segment, carrying straight on from the current state: the sticky segment, or the only child, or, with several, it opens the list. The ▾ beside it lists every child at any time (faint when there is only one). At the end of a segment with no children it is off.
- The **end-of-segment dropdown** picks what playback does at the end of a segment. **Stop** stops. **Loop** plays the segment again from frame 0. **Next** (the default) carries on into the sticky segment or the only child, saved or not, unless an agent session has it open. **List** carries on down the segment list in tree order (whether folded or filtered out) to the end of the list, or to the end of the focused branch, so playing a root segment in List mode plays the whole tree. Each option has a tooltip. Below them, **Stop at a changed ending** (off by default) pauses at the end of a segment whose end hash just came out different from its saved file (**!**), before the segments below replay, so the edit can be undone; play again to go on. It stops only at the first one in a run, not at every segment below it.
- The **record button** (a red circle) turns [record mode](#recording) on and off; the ▾ beside it holds the recording options.
- Speed: a dropdown of 0.1×, 0.25×, 0.5×, 1×, 2×, 4×, 8× and MAX, with − and + beside it. The - and = keys do the same (+ too, where a keyboard has it unshifted), also while recording, and so do Play slower and Play faster in the Emulation menu.
- Reaching a segment's last frame [records its hashes](playback.md#recording-hashes) as an unsaved change. A pass that runs from frame 0 to the end without a jump or an edit also fills the local database, as verifying does: snapshots, previews, coverage and first hits. A pass broken by a jump or an edit keeps the snapshots it took. The label beside the transport says the segment's status.

## Recording

Record mode writes what you hold on the keyboard into the piano roll. It is a mode you switch on and off with the record button (or Escape to stop), separate from playing or paused: switching it on doesn't start playback. While it is on, the button is red with a white circle, the transport and the roll's ruler are tinted red and the picture has a red frame. It is off on an agent's read-only draft.

**Keys.** File > Keyboard mapping… (also in the ▾ menu) sets a key for each button of the controller being recorded (listed by the core's or the project's names for them, with libretro's in brackets), and the two recording keys, Commit and Rewind. Click a key, then press the new one. The defaults are WASD for the d-pad, J = B, K = A, U = Select, I = Start, Enter = Commit and Backspace = Rewind; X, Y, L and R have no key until you give them one. **Sticks:** below the buttons the dialog lists the four directions of each stick the controller has (by the project's names for them where it has any, such as the N64's C buttons). A key on a direction pushes the stick all the way that way while it is held, and two keys on one stick give a diagonal; with both keys of one axis held, right and down win. A stick with a key on it records like a button: with Overwrite all inputs on, a frame recorded with the key up lets the stick go on that frame. A stick with no key keeps whatever values it has. The keys are saved per machine in `[keyboard]` in `.local/local.toml`. While recording, these keys go to the game: the GUI's own shortcuts that only make sense when not recording (Home, End, E, renaming, the roll's Delete) are off, and Stop recording (Escape), play/pause, stepping, the speed keys and the Ctrl/Cmd shortcuts such as undo and save stay live ([Keyboard](#keyboard)).

**Options** (the ▾ beside the record button, saved in `[record]` in `.local/local.toml`):

| Option | Default | What it does |
| --- | --- | --- |
| Rewind clears inputs | off | Rewind also clears the input on each frame it leaves. Shift+Rewind does the opposite of this setting |
| Overwrite all inputs | on | Each recorded frame clears every controller's input on that frame, so only what you hold is left. Off: held buttons are only added and nothing is released, to record player 2 over player 1, say |
| Extend segment | off | Recording past the last frame makes the segment longer. Off: playback pauses at the end and record mode stays on |
| Controller | player 1 | The controller the keys drive |

There is one way of recording, with two ways to move through the frames, and you can go from one to the other at any frame:

**Playing.** Space plays and pauses as it does with record off, and every frame played records what is held, at the selected speed. A tap starts or stops playback, and holding Space plays until you let go.

**A frame at a time.** Commit (Enter) writes the buttons held to the next frame and steps to it, whether playback was running or not; held, it keeps committing at the playback speed after a short delay (0.1× is there for this). Rewind (Backspace) steps back one frame without changing anything, unless it clears (above); held, it keeps going back. Both leave playback paused: after a rewind nothing is recorded over until you say how to go on, with Commit for exact frames or with Space to play on, slower if you like (the - key). The left and right arrow keys step without recording, over frames that are already right.

**Undo and hashes.** One recording pass is one undo step: the frames played from Record on until it goes off or until Commit, Rewind or a step back (pausing and playing on stays in the same step), or one press or hold of Commit or Rewind. Recording is an edit like any other: the segment loses its end hash and later checkpoints, and needs play until it is played to its end. Playback isn't paused for it ([return to the edit](editing.md#return-to-the-edit) doesn't apply while recording).

## Keyboard

Every key the GUI acts on is in one keymap (`crates/dj-gui/src/keys.rs`): the keys that play the recorded controller's inputs, the two recording keys, and a shortcut list for each of the GUI's own actions. The GUI reads the keyboard once a frame, before anything else:

1. A key cell waiting for a press (Project settings' Controllers and Shortcuts pages, or File > Keyboard mapping… with no project open) takes the next key, and nothing else sees that frame's keys: no shortcut runs, no dialog closes and no field is typed in. Escape stops the wait and binds nothing.
2. A text field with focus keeps every key.
3. Otherwise each action whose shortcut was pressed runs, if it is live:

| Live | Actions |
| --- | --- |
| Always | Save (Ctrl/Cmd+S), Undo (Ctrl/Cmd+Z), Redo (Ctrl/Cmd+Shift+Z, Ctrl/Cmd+Y), Cut, Copy, Paste at play cursor (Ctrl/Cmd+X, C, V), Select every press (Ctrl/Cmd+A), Play / pause (Space), Step forward and back (Right and Left), Play slower and faster (- and =) |
| Not recording | Go to start (Home), Go to end (End), Add event at playhead (E), Add RAM write at playhead (no key), Trim to playhead (no key), Rename the selected segment (Enter, F2); with presses selected in the piano roll, Delete the selected presses (Delete, Backspace), Clear the selection (Escape), Move them up or down a row (Alt+Up, Alt+Down) |
| Recording | Stop recording (Escape) |

While recording, a key that plays the game (an input's key, Commit or Rewind) is the game's: a shortcut on that key without Ctrl/Cmd or Alt doesn't run. Play / pause and Commit are both live while recording, so they never share a key: giving one the other's key takes it from the other, and a `commit` that `local.toml` has on Play / pause's key (as dj wrote it when one key did both, an option choosing which) is read as Enter. Recording, a tap of Play / pause's key starts or stops playback, and holding it plays until you let go. A held key repeats only the actions that should (stepping, moving presses, undo and redo), so holding Space never flicks between play and pause. Shortcuts with more modifiers are matched first, so Ctrl/Cmd+Shift+Z is Redo, not Undo.

**Shortcuts** in Project settings lists every action with its shortcuts. Click one and press the keys to change it (with Ctrl/Cmd, Alt or Shift held, they are part of it), **x** takes it off, and **+** adds another. A shortcut given to one action leaves any action that had it; a key can be both a shortcut and an input's key, and a **!** beside a shortcut says recording takes that key for the game. **Default shortcuts** puts them all back. The menus and the transport's tooltips show each action's first shortcut. Only the shortcuts that differ from dj's are saved, in `[keyboard.shortcuts]` in `.local/local.toml` ([config.md](config.md#locallocaltoml)). Escape and Enter in a dialog (close it, confirm a field) aren't actions and can't be changed.

## What playing stores

Playing a segment here is also a pass that fills the local database, in two parts, each with a tick in the Emulation menu. Both are on unless you turn them off, and turning one off is for a core that only just keeps up with real time (the N64's, which runs an interpreter).

- **Track coverage while playing** (only in a project that tracks coverage, [coverage.md](coverage.md#turning-it-on)): every frame's coverage is gathered, the coverage map lights up as code runs, and at the end of the segment its coverage goes into the database. That costs a little each frame and a pause at the end of the segment the first time its content is played. Off, none of it happens.
- **Store snapshots while playing**: now and then a state is hashed and stored in the database, with a preview picture where `[cache]` asks for one, which is a pause each time. Off, they aren't stored.

Hashes are still reached and recorded with both off, snapshots for stepping back are still kept in memory, and a segment's end state is still stored for the segments below it. In a project that tracks coverage, a segment played with Track coverage while playing off has no full pass stored, so the tree goes on showing that it needs play ("not played here"), and its hover text says to verify it. **Verify all segments** fills in what was left out whatever these are set to, and so does playing with them on. The ticks are kept for this machine (`[gui] track_coverage` and `[gui] store_snapshots` in `.local/local.toml`), and are also on the Local page of Project settings. Changing one while a segment plays holds from the frame shown.

## Comparison cores

A comparison core is another libretro core (a decomp built as a core, or the same emulator
in another build or with other options) that runs beside the baseline on the same input
lines. The project lists them as `[[compare]]` entries ([config.md](config.md#compare-optional-repeatable)).

The **Compare** menu holds these controls: Comparison core, Run, Sync now, Check parity, and
Re-run old failures (Stop re-running while it runs). They're only in the menu, not in the
transport.

- **Comparison core** (greyed out when the project has no entries) picks one, or None. A core
  loads when you pick it and unloads when you pick another or None; only one is loaded at a
  time, and none is when the app starts. If it fails to load, a dialog says why and only the
  baseline shows.
- **Run** pauses a loaded comparison core without unloading it. Turned back on, it syncs.
- The pictures sit side by side under their names, with the comparison core's state beside
  its name: **in step**, **paused**, **waiting to sync** or **out of sync** (with the reason
  over its picture). Drag the divider between them to resize; double-click it for an even
  split.
- Each frame the baseline runs, the comparison core runs the same frame with the same input
  lines, on saved and unsaved segments alike, whatever their status. After a jump the comparison core is
  synced to the baseline before the next frame shown ([connectors.md](connectors.md#comparison-cores)):
  when you're paused, the frame shown is re-run so both pictures show it. **Sync now** tries
  again after a failed sync (in the menu, also after a stop at a failure).
- **Check parity** (off when the app starts) checks that the cores agree: as the core
  itself judges it, at the events it answers ([connectors.md](connectors.md#events)), or,
  for the same emulator (`sync = "state"`), by comparing system RAM byte for byte after
  every frame. While it's on, every
  frame is drawn, so a failure shows its own frame.
- **Stepping back** doesn't sync at every step. The comparison picture fades, with
  "waiting to sync" beside the core's name, and the core syncs once no step back has come
  for 0.6 seconds, so holding the key stays quick. Dragging the ruler works the same way:
  the sync comes when the button is let go.
- **Pre-roll.** When the comparison core's `[[compare]]` entry sets `preroll`
  ([config.md](config.md#compare-optional-repeatable)), with Check parity on or off, a seek
  starts that many frames before the frame asked for and plays up to it unseen, so the
  core has copied the baseline by then. Near the start of a segment the frames come from
  the segment above: the baseline plays the parent's last frames behind the scenes, with
  the segment shown, the roll and the picture left as they are, and comes out at frame 0
  the way playback does. The status bar says "Pre-roll for frame N" while it runs. The
  first time, the parent is played from its nearest stored snapshot, and the state where
  the pre-roll starts is stored in the local database, so later ones run only the
  pre-roll's own frames. There is none in the segments above when the parent's start
  isn't stored (it would mean playing the tree from further up), or when an edit means
  the parent no longer ends where the segment shown starts; the core then copies the
  baseline at the frame shown.
- **Any failure stops playback**: a parity failure, a core that says it can't go on (a
  halt), a failed sync. Both cores stop on that frame, and the comparison picture stays faded with
  the reason over it, the state **stopped** and the frame of the last jump before it
  (where the comparison core's run started). Playing or stepping on syncs it again first, as after a jump;
  after a failed sync, playback carries on without the comparison until the next jump or
  **Sync now**.
- **The comparison core runs in dj-gui's own process**, beside the baseline, so that it
  can read the baseline's memory directly. One that crashes takes the window with it, and
  one that hangs freezes it, as the baseline core does
  ([below](#if-dj-gui-crashes-or-hangs)). Your unsaved edits are kept, and the note shown
  on the next launch names the comparison core and the call it was in ("comparison core in:
  dj_handle_event"). To debug a comparison core, attach a debugger to `dj-gui` itself.

### Parity

Each frame checked with **Check parity** is a test. While it's on, the coverage connector's
flags are read after every frame, so each frame's code is known on its own. The results are
kept in the local database, separately for each `[[compare]]` entry
([database.md](database.md#what-it-holds)):

- A frame that **passed** adds the code it ran to the passes of the comparison core's
  **build**: the sha256 of its library when it was loaded. A rebuilt library is a new
  build and starts with no passes.
- A frame that **failed** (a parity failure or a failed tick) is kept with how to reproduce
  it: the build, the segment and frame of the last jump before it, the failing
  segment and frame, where in the frame the verdict came (a breakpoint's name, or the frame end), the reason, what differed (when the check says:
  [connectors.md](connectors.md#parity)), and the code that frame ran. Failed syncs aren't
  kept. The failure's message and its hover in the list show what differed;
  `dj parity explain` traces who wrote it ([cli.md](cli.md#parity)).

A core that takes events gives its verdicts where it chooses, so a verdict can speak for
more than one frame: a match credits the frames since its last verdict, and a failure is
kept at the frame it was given in, with the name of the breakpoint it answered (or "the
frame end") in its message. Frames the core didn't judge count as not checked.

Passes are added to what the database already has, never written over, so two dj-gui
windows on one project both keep theirs. Results another program writes appear within
about a second.

The Functions tab's **Parity with "core"** section counts the instructions with parity,
failed and not checked, and lists the failures, newest first. Click one to show its frame.
**Re-run** jumps to where its run started and plays to its frame with Check parity on (through
the segments in between, if that was in a segment above); **Clear** forgets it. **Re-run old
failures** re-runs every failure from an older build, one after another (**Stop** ends it),
and the status bar says how they went. The map's **Parity** tab colours the ROM map and the
function list by parity alone; **Combined** (the default) lays purple, orange and red over
the coverage colours:

| Colour | Meaning |
| --- | --- |
| Purple | Parity: frames that passed with this build ran it, and no failing frame did. Brighter as more of the code that ran has parity. |
| Red | A frame that failed with this build ran it. A later pass doesn't clear it: clear the failure once it's fixed, or Re-run it. |
| Orange | A frame that failed with an older build ran it. A Re-run that passes now clears it; one that fails turns it red. |
| Grey-green | Ran, but in no frame checked against this build. |
| Dark grey | Never run. |

Any frame that fails marks everything it ran, so code every frame runs (the NMI handler,
the main loop) turns red with any failure. The selected function shows its parity counts
and links to the first failing frame that ran it.

`dj parity` checks the same way from the command line ([cli.md](cli.md#parity)), as do
agents' `parity_check` jobs ([mcp.md](mcp.md#parity)), and their results show here too. A
decomp's CI can run it after each build ([ci.md](ci.md)).

## Menus

| Menu | Holds |
| --- | --- |
| File | New project… ([below](#new-project)), Open project…, Save (Ctrl/Cmd+S): writes every unsaved segment and moves drafts into `segments/`; when that would save segments that need play it offers **Verify, then save** or **Save anyway**. Verify, then save saves at once only if the verify changed no ending; otherwise it stops with the changed endings marked **!** and offers **Save**, **Save anyway** or **Review first**, so nothing unreviewed is saved without asking. Save selected segment (writes only that segment's file), Revert selected segment (drops only its unsaved changes and puts back its file; undo brings them back), Reload all from disk (every segment, dropping all unsaved edits), Options… (not yet: GUI preferences), Keyboard mapping… ([below](#recording)), Quit. With unsaved edits, Open, Reload all and Quit (also the window's close button) ask first: **Save and …**, **Discard and …** or **Cancel**. Drafts nobody edited here don't count: they stay in `.local/drafts/`. |
| Edit | Undo, Redo, Cut, Copy, Paste at play cursor ([editing.md](editing.md#undo-cut-copy-and-paste)), Select all (Ctrl/Cmd+A: every press in the piano roll), Drag to draw inputs (off to begin with; [editing.md](editing.md#piano-roll)); then the segment edits, Add event at playhead (E) and Add RAM write at playhead ([editing.md](editing.md#markers)) |
| View | Zoom in, Zoom out, Follow playhead, Return to the edit ([editing.md](editing.md#return-to-the-edit)), Show every joypad button, Stick pad ([editing.md](editing.md#stick-axes)), Debug console ([below](#debug-console)) |
| Project | Verify all segments, Replay everything, Use the local database ([database.md](database.md#in-the-gui)), Track code coverage ([coverage.md](coverage.md#turning-it-on)), Set ROM…, Set core…, Project settings… ([below](#project-settings)) |
| Emulation | Play/pause, step, go to start or end, Export save RAM, New root segment from this save ([editing.md](editing.md#a-root-from-a-save-file)), Track coverage while playing and Store snapshots while playing ([below](#what-playing-stores)), Snapshot memory |
| Compare | Comparison core, Run, Sync now, Check parity, Re-run old failures or Stop re-running ([above](#comparison-cores)) |
| MCP | Enable MCP (off by default), Show agent drafts, follow an agent session, Stop following, Share my view with agents ([mcp.md](mcp.md#the-gui)) |

## New project

**File > New project…** (and **New project…** where no project is open) makes a project as `dj init` does ([install.md](install.md#a-first-project)), in one form:

The form has five sections:

| Section | Field | What it is | Starts as |
| --- | --- | --- | --- |
| Project | Name | The project's name | The folder's name once one is chosen; the ROM file's name for a project in `.dj`, or while there is no folder |
| | Folder | The project's own folder: `config.toml`, `segments/` and `blobs/` go straight into it. It is yours to choose, and never filled in from the ROM | empty |
| ROM | File | The game's ROM. Choosing it sets the name and the core | empty |
| | Copy it into the project's folder, as | Copies the ROM into the folder under the name beside it, and the project uses the copy. The name must be a file name alone, and a file already there is never overwritten. The name starts as `baseline` with the ROM's own ending (`baseline.nes`), which some cores tell the console from, so keep it if the core needs it | off |
| Core | Core | The cores in the folders dj looks in (`$DJ_CORES`, `cores/` next to the program, `build/cores/`), the one for the ROM's console marked as suggested, and **Other core file…** | None selected |
| Symbol map (optional) | File | The project reads it where it is, by its path from the project's folder (`../build/game.dbg`), so a map your build writes again is followed. One can be added later in Project settings | none |
| | Copy it into the project's folder, as | Copies the symbol map into the folder under the name beside it, and the project reads the copy. The name starts as `symbol` with the map's own ending (`symbol.dbg`); the format is recorded in the project, so the name needn't say it | off |
| Options | Add a .gitignore to the project folder | Puts `.local/`, and the ROM when it is in the project's folder, in the folder's `.gitignore`. If the folder already has one, the lines are added to it. Off: dj writes no `.gitignore` | on |
| | Make a first segment | A root segment of 60 frames from power-on, to record into | on |

Choosing a ROM selects the core for its console whenever no usable core is selected; a core you chose yourself stays. With no core selected the form says nothing about it, and **Create project** just waits, until you open the core menu or choose a ROM that dj finds no core for.

Once the ROM and the core are chosen, dj-gui loads the core with the ROM and shows what the project would pin: the console, the core's build, whether coverage is recorded and where, what is hashed, the snapshot preset and the controller ([config.md](config.md#console-defaults)). If the core can't load the ROM it says why. Nothing is written until **Create project**, which makes the project and opens it.

### Project settings

**Project > Project settings…** edits `config.toml` and this machine's `.local/local.toml` in one table ([config.md](config.md#layering)). Sections are on the left; **Search settings** finds a setting by its name or description in any of them. **Project** holds the project's name and, under their own headings, the ROM's and the core's settings. Each setting's name is on a line of its own, with its two cells under it.

| Part | What it does |
| --- | --- |
| Project column | The setting's value in `config.toml`, which everyone on the project shares. An empty cell names the value that holds, "default (small)", or says "not set" where there is no one default (a path, a name) |
| This machine column | The value in `.local/local.toml`, which wins on this machine. It shows "inherit" until it is given a value of its own (what it inherits is in the Project cell beside it); emptying it goes back to inheriting |
| Local | Near the end: the settings that are this machine's own, under the headings App, Recording and Agents. They have no Project column, and an empty cell names the default: "default (off)". (If `config.toml` does set one of them, the column shows under that heading.) |
| A dot on a cell | The cell is changed and not saved. Hover for what the file has; click to put it back. The section's name carries the same mark with a count |
| "pinned" beside a setting | Pinned: every segment's hashes were recorded with it (the ROM's hash, the core's build, what is hashed, the tick). Its mark is the warning colour, and the window says how many changes mean every segment needs play again |
| `#` beside a cell | The setting's comment in that file: the `#` lines directly above it. Bold when there is one (hover to read it); click to edit it under the table. A setting the file doesn't have can't carry one |
| `#` beside a section's name | The comment above that section's table in `config.toml` |
| Lists (`hash.regions`) | One chip per name: click a chip to remove it, type a name and press Enter to add one |

**Save** writes only what changed, a key at a time: the rest of each file, its comments, order and spacing, stays as written. Both files are checked as a project first, and nothing is written if the project wouldn't open (a missing name, a value of the wrong kind). Saving opens the project again, so segments with unsaved edits have to be saved or discarded first. **Discard changes** puts every setting back to what the files have and leaves the window open; **Close** closes it. Either asks first in a pop-up when changes aren't saved: **Discard changes** there goes ahead, **Cancel** returns to the settings. The window opens 900 points wide (less in a smaller app window) and can be moved and resized within the app's window.

**Controllers** holds the project's `[[ports]]` and this machine's recording keys (`[keyboard]`). Each port is a section that opens. The line that stays shows its number, its device and a **Hidden** tick, which leaves the whole controller out of the piano roll (`hidden = true`), so a hidden port can be seen without opening it. A hidden controller still shows in a segment that sets inputs on it (only those inputs), and when the roll shows every button. Inside are the port's number and **Device** (what is plugged in at power-on), **Remove port**, and a table of its inputs:

| Column | What it is | Saved in |
| --- | --- | --- |
| Input | The input as segment files name it (`B`, `L2`, `LEFT X`). The table lists the inputs the loaded core names on that port, with each named stick's two directions under it, and any the file already labels or hides. For a core that names none, or when no core is loaded, it lists every joypad button | |
| Core calls it | The core's own name for the input | |
| Label | What the piano roll calls it instead. Empty uses the core's name. A label on a stick's direction makes it a button ([config.md](config.md#naming-the-controls)) | `config.toml` |
| Show | Unticked, the input is in the port's `hide` list and the piano roll leaves it out | `config.toml` |
| Key | The key that plays the input while recording ([Recording](#recording)). Click it, then press the key; Escape cancels and is never bound; the small **x** takes the key off. A key given to one input leaves the input that had it. A stick's axis takes no key; its directions do | `.local/local.toml` |

There is one set of keys, for whichever port is being recorded, so every port's table shows the same ones. Under the ports are the two recording keys, **Commit** and **Rewind**, and **Default keys**, which puts back these keys and not the shortcuts. **Shortcuts**, the last page, holds the keys for the GUI's own actions ([Keyboard](#keyboard)). File > Keyboard mapping… opens this page (with no project open, it opens the keys in a dialog of their own).

Labels, Show and Hidden only change what the GUI shows: no segment or hash depends on them. The window edits the project's ports; a `[[ports]]` list in `local.toml`, which replaces the project's whole on that machine, is edited in the file, and the page says when there is one.

**Symbol maps** (`[[symbols]]`) has two tabs, **Project** and **This machine**, for which file's list is shown: `local.toml`'s list replaces the project's whole, so this machine either inherits the project's list or has one of its own. **Give this machine its own list** starts it as a copy, **Back to inherit** removes it, and **Put back** returns the list shown to what the file has.

A symbol map is a row with its file and format. The file can be typed, or chosen with **Browse**, which writes it as its path from the project's folder (`../build/game.dbg` for one beside it) and copies nothing; a file that shares no folder with the project keeps its full path, and the window says that it only works on this machine. Browse also sets the format from the file's name when none is chosen. **More** opens `rom_header`, `region` and `cpu_base` under it (hex with `0x` is read), and **Up** reorders: symbol maps are read in order, and the first to describe some bytes wins.

A list is saved entry by entry: an entry that didn't change stays as written, and a key the window has no cell for is kept.

**Core options** (`[core.options]`) lists every option the loaded core has, with those the files set:

| Part | What it does |
| --- | --- |
| Project / This machine | The option's value in each file. Each is a menu of the values the core takes. An empty Project cell names the core's default, "core's default (enabled)"; an empty This machine cell says "inherit" |
| A dot before the name | The option isn't at the core's default. Hover the name for the default |
| A greyed name | The files set the option, but this core doesn't read it |
| `#` | The option's comment, as for any setting |

Every option is pinned: changing one means every segment needs play again. When the core isn't loaded (no ROM or core set), only the options the files set are listed, as text. Search finds an option by its name.

**Comparison cores** (`[[compare]]`) has a section that opens per core, its name on the line that stays. Entries are shared by name across the two files, so each key has a Project cell and a This machine cell, as the plain settings do: `path` (with **Browse**, which sets this machine's), `content`, `sync`, `preroll`, `options`, `build` and `sha256` ([config.md](config.md#compare-optional-repeatable)). `content` is typed: `true`, `false`, or the path of a file. `options` are the core's own; this machine's are added to the project's. When that comparison core is loaded (Compare > Comparison core) as the settings open, each of its options is a row with a menu of the values the core takes in each file's cell, as on the Core options page; otherwise they are added as `NAME=value` and removed with a click. A core can also be this machine's alone, all of it in `local.toml` with nothing in the project: **Add for this machine only** makes one, and the **In the project** tick on an entry's line says which it is (cleared, the Project cells are greyed out; clearing it on a core the project has takes the entry out of `config.toml` on Save). Renaming or removing an entry does so in both files. A key the window has no cell for is kept, and the section names it.

**Decoders** (`[[decoders]]`) is a list like Symbol maps: a row per plugin with its `path` and **Browse**, and `sha256` and `name` under **More**.

- A process holds one core at a time, so the check lets go of the open project's core; **Cancel** loads it again. Unsaved edits aren't touched: opening the new project asks about them as Open project… does.
- If the core dj suggests isn't on this machine, the form names the script that builds it.
- Core options and a core build id of your own are `dj init`'s flags (`--option`, `--core-build`), or edit `config.toml` afterwards.
- New project… waits while a job (verifying, a parity check) is running.

## Debug console

**View > Debug console** (off when the app starts) opens a log at the bottom of the sidebar, below
the coverage map: what dj says while it runs. It holds the warnings and notes dj prints (a
core option the core doesn't declare, a core build other than the project's), the cores' own
log messages (libretro's log interface: info, warnings and errors), what decoder plugins print in their worker processes, and
the status bar's messages. Lines show the seconds since the app started and where they came
from (`dj`, `core`, `compare`, `decode`, `dj-gui`). Filter by text, show or hide Info, Warn
and Error, **Copy** the lines shown (for a bug report) or **Clear** them. Drag its top edge to
resize. It keeps the last 5,000 lines, in memory only. Everything in it also goes to
stderr, as before (on Windows a release dj-gui has no console, so this is where it shows).

## If dj-gui crashes or hangs

The baseline core and a comparison core both run in dj-gui's own process, so a core that
crashes takes the window with it, and one that hangs freezes it. What dj-gui does so that costs nothing you can't get back:

- **Unsaved edits are kept as you make them**, in `.local/recovery/` (checked once a second).
  The next time the project opens after dj-gui didn't close normally (a crash, a hang you
  quit by force, a power cut), a window offers them back: **Restore** brings them back as
  unsaved edits (Undo takes them back), **Discard** drops them.
- **It says what happened.** A crash writes `.local/crash-gui-<pid>.txt`: the signal (on Windows, the exception code), the
  core, the segment and frame playing, and the libretro call it was in (`retro_run`,
  `retro_serialize`, ...). If the window stops updating for 10 s, the same note is written
  as "stopped responding" (and removed if it recovers). The next launch shows the note in
  the same window.
- A normal close (with edits saved or discarded) removes both.

## Limits

- Buttons and stick axes get piano roll rows; lightgun and pointer inputs don't yet. Stick values are set with the mouse, in the roll's axis rows or in View > Stick pad ([editing.md](editing.md#stick-axes)); recording writes a stick only all the way, from a key. They can't be selected, moved or copied.
- Recording uses the keyboard only (no gamepads yet), for one controller at a time, and the default keys don't cover X, Y, L or R or the sticks. A key pushes a stick all the way: part-way values are set in the piano roll.
- One comparison core at a time, and it has no sound. Same-file copies (a comparison core that is the baseline's own library) are tested on Linux only.
- MAX speed runs on the UI thread.
- Tested on Linux and macOS; Windows has not been tried.
