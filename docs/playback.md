# Playback and state hashes

How a player turns segments into emulator runs, and how hashes prove the runs still match
what was recorded. This is normative for format version 1.

## Playing a segment

To play segment `R`:

1. Walk `parent` links from `R` up to its root segment.
2. Load the ROM, apply core options and port devices from `config.toml`.
3. If the root segment has `snapshot`, `retro_unserialize` it. If it has `sram`, copy it
   into save RAM.
4. For each segment from the root segment down to `R`: check `start-hash` if present,
   apply each frame's lines and call `retro_run()`, check `checkpoint` and
   `end-hash` if present.

Players may skip step 4 for ancestors by loading a cached local state taken
at an ancestor's end. They may do so only if that state was produced by this
same setup, its hash matches the ancestor's `end-hash`, and the ancestor's
recorded hashes hold (see [below](#status)), so nothing above it has changed since. Otherwise they play
the chain from the root segment.

A player that has just finished a segment may go straight on into one of its
children without reloading anything. The core is already in the child's start
state; the player only releases all inputs and sets port devices for the child
([frames](segments.md#frames)).

## One pinned setup

State hashes are only meaningful for one core build, one ROM, and one set of core
options, all pinned in [config.toml](config.md). A different build is a different
project, or a re-validation of this one (see [below](#status)).
`dj init` records every core option's current value, not only the ones you changed, so
the setup stays pinned when a core's defaults change.

## State hashes

A state hash identifies "where the game is" without shipping memory.
Every hash in the format (state hashes, checkpoints and blob names) is the first 32
hex digits (128 bits) of a BLAKE3 digest, with no prefix: the format version pins the
algorithm, so changing it would be a new version. A state hash is the digest of, for
each region in `[hash].regions` in order:

```
region name (ASCII) | 0x00 | size as u64 little-endian | region bytes
```

Bytes that `[hash].exclude` names ([config.md](config.md#hash)) are hashed as zero.
The region's size and the other bytes' positions stay as they are.

Only memory the core exposes through `retro_get_memory_data` (or the
memory maps, for `BUS:<start>-<end>` ranges) can be hashed. System RAM is
the usual choice. Snapshot blobs themselves are not hashed for this
purpose, because they hold emulator internals (timers, audio buffers) that
change with core versions even when the game is in the same place.

A segment's `start-hash` must equal its parent's `end-hash`.

## Logic ticks (draft)

Frame numbers are the clock, but they are not always the game's clock. Games
that run their logic once per vertical blank (most 8- and 16-bit games) have
one logic tick per frame. Others (most N64 games, and any game that lags) run
logic at their own rate, so "frame 812" does not mean "tick 812".

A project can declare what counts as one logic tick:

```toml
[tick]
exec = "PRG:0x1F3A"       # a tick is each execution of this ROM location
```

dj counts ticks while the core runs: the location is a breakpoint in the coverage
connector, which calls dj each time it is reached. Tools report ticks
next to frames (`frame 812, tick 790`), so events and parity checks can be
lined up by tick. In the Thwaite example, the tick is `doStateAction`: menus
run 0 ticks, and a 300-frame segment that pauses the game runs 130.

Input lines stay keyed by frame in v1, because that is what a core consumes. Keying input by tick is **(reserved)** for a later version
once it has been tried on a multithreaded game.

## Status

Every tool shows one status for a segment, the answer to "has this machine played this
exact content, and did it end as recorded?":

- **Verified:** its recorded hashes hold, and this machine has a full pass of its current
  content that ended with the recorded `end-hash`.
- **Needs play:** nothing here says how it ends now. Playing it to its end settles it,
  whatever the reason.
- **Changed:** a pass ended differently from what is recorded. A person decides whether
  that was intended ([below](#recording-hashes)).

The status is never stored. Tools work it out from two things: the hashes recorded in the
project's lock file ([segments.md](segments.md#the-lock-file)), which everyone shares, and
the local database, which says what this machine has played.

### When recorded hashes hold

A segment's hashes are the `start-hash`, `end-hash` and checkpoints on its line of the lock
file, and it has them only while that line applies: while it was recorded for the lines the
segment has now. Its recorded hashes **hold** if it has an `end-hash`, its `start-hash` (if any)
equals its parent's `end-hash`, and its parent's hashes hold. Otherwise the segment needs
play, for one of these reasons:

- **unrecorded:** it has no `end-hash` (it is new, or was edited, in dj or outside it, and
  not played to its end since);
- **stale:** its `start-hash` differs from its parent's current `end-hash` (the parent was
  edited and re-recorded);
- **waiting:** a segment above it needs play, so its start state rests on something that
  has changed.

This half comes from the committed files alone, so it is the same on every machine. (The code and
the database's `status` column call it *clean*, and its opposite *dirty*.) Verifying such
a segment means playing it from its parent's end state and recording the hashes it reaches
([below](#recording-hashes)). Its children may then be stale in turn, and so on down the
tree.

When a segment is edited, its `end-hash` and every `checkpoint` after the first edited
frame go, because those states are no longer known: dj's editors keep the hashes before the
edit, and an edit made with anything else drops them all, since the segment's line in the
lock no longer applies. The segment and everything
below it need play until it is played to its end and the new hashes are recorded. Editing
only `[EVENT]` or `[SCREENSHOT]` lines changes no state, so it keeps every hash, and the
segment's status: those lines are notes on a play, and a stored pass is filed without them
(below).

### What this machine has played

Hashes that hold say the committed files agree with each other, not that anything here
has checked them: every segment of a fresh clone has hashes that hold, and so would a lock
file written by hand. A segment whose hashes hold is
verified once the local database ([database.md](database.md)) has a full pass of its
current content (this setup, its start state and the lines that can change what the game
does) that ended with the recorded
`end-hash`. Until then it needs play, with the reason **not played here**. If that pass
ended differently, the segment is **changed**. In a project that tracks coverage, the
pass must have gathered it.

With no local database (`--no-db`, or `database = false`), there is nothing to ask, and a
segment whose hashes hold is shown as verified.

Saving a segment that needs play is allowed, but the GUI offers to verify first: saved as
it is, it says only that it hasn't been checked.

## Recording hashes

Playing a segment to its end records its hashes, as long as its start is trusted: it
played from where its parent ends, and the parent's recorded hashes hold (a root segment
starts where it starts). Then:

- With no `end-hash` yet, its `start-hash`, `end-hash` and `start-frame` are recorded.
- If it still ends with its recorded `end-hash` and checkpoints, only its new `start-hash`
  is recorded: it was **checked again** (`dj verify` prints `rechecked`).
- If the end hash or a checkpoint differs, the new hashes are recorded anyway: its
  **ending changed**. The tools don't judge whether that matters (an upstream change has
  clear consequences, and the author knows whether it was intended). The GUI shows a
  segment whose unsaved ending differs from the one saved for it as **changed**, with a **!**
  next to its dot, until it is saved; undo or reload takes the change back. `dj verify`
  lists them.

A segment below one that needs play waits for it.

In the GUI these are unsaved changes, like edits: File > Save (Ctrl/Cmd+S) keeps them. On
the command line `dj verify` writes them to `segments.lock` (changed endings only with `--accept`).

## Checking hashes

From the command line:

- `dj check` plays every segment and exits with status 1 when a segment's hashes differ from the recorded ones. A segment with no hashes yet proves nothing: it passes with a note, or with `--strict` fails too, which is what CI wants. It writes no file.
- `dj check --from-power-on` plays every chain from power-on instead of from each parent's end state, which checks that snapshots round-trip exactly.
- `dj check SEGMENT...` checks only those segments (`--tag NAME` those with a tag, `--children` adds the ones below), each from the nearest state stored for a segment above it, or with `--from-power-on` from power-on. `--screenshots DIR` saves each one's last frame, and `--shot 60,120` other frames of it.
- `dj status` prints the tree with each segment's status and plays nothing: no mark for verified, `~` for one that needs play, with the reason after its title, and `!` for one whose last full pass on this machine ended differently from what is recorded. With no local database it says so, and verified then means only that the recorded hashes hold. It reads the database for the setup played last, as `dj summary` does, since it loads no core.
- `dj verify [SEGMENT [--children]]` plays every segment that isn't verified (or that segment, and with `--children` those below it; `--force` plays even what is stored), top down, and [records](#recording-hashes) the hashes each reaches in `segments.lock`. It is the one command that writes hashes. The command line has no **!** to review, so a changed ending is listed and not written, the segments below it wait, and the command exits with an error. `--accept` writes changed endings too and carries on below them. `dj clean` is the command's earlier name, and still runs it.

In the GUI, the segment tree shows a dot for each segment's status: green for verified, a
gray ring for one that needs play, and coral with a **!** for one that changed. Hovering
the dot gives the reason and what to do. Reaching a segment's last frame
[records its hashes](#recording-hashes) as an unsaved change. **Project > Verify all
segments** (or **Verify this and below** on a segment's menu) does the same for every
segment that isn't verified, top down.
