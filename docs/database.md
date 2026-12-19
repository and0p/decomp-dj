# The local database

`.local/cache.db` is a SQLite file that holds what playing the project produced. It is a
cache: every row is a fact worked out from (setup, start state, inputs), so the same key
always gives the same answer. It is never committed and never "saved": any full pass
writes it the moment it finishes, whether you watch it in the GUI, verify or let an agent
play, and everything in it can be rebuilt by playing the project. Verifying fills in what
is missing as it goes ([below](#in-the-gui)). The design and its reasons are in
[CACHE_PLAN.md](../.agents/_archive/CACHE_PLAN.md).

The database is optional. Without it (`--no-db`, or `database = false` in
`.local/local.toml`), the tools play from power-on, or from the nearest snapshot in
memory. It only makes things faster, except for coverage reports, which read it.

## What it holds

Rows are keyed by each segment's **content key**: a hash of its setup, start state and
the lines that can change what the game does (for a root, also its `sram` and `snapshot` blob ids). An edit to those gives a segment a new key, so it invalidates only that segment's rows.

`[EVENT]` and `[SCREENSHOT]` lines are notes on a play, not part of it, so they are left
out of the key: adding, editing, moving or deleting one keeps the segment's rows, its
coverage and its [status](playback.md#status). A marker added that way gets its snapshot
and preview the next time a pass plays through its frame (at once, if a pass in the GUI
has yet to reach it); until then, going to it starts from the nearest stored snapshot
before it. (Keys used to take in every line. Rows an older database holds for the current
segments are filed under their new keys when it is opened.) The lock file's digest
([segments.md](segments.md#the-lock-file)) leaves the same lines out, so a marker edit
changes neither.

- **Snapshots** of the core state at frame 0, every `diff_every` frames, at markers, and at the end of segments with children. Each is split into pages that are stored once by hash and compressed with zstd.
- **Previews** (PNG) at the start of each segment and at markers.
- **Coverage** flags for each segment, and the frame at which each ROM byte first ran in it, which `dj xref` reads ([coverage.md](coverage.md)).
- **Parity** with comparison cores ([gui.md](gui.md#parity)), not keyed by content:
  `parity_passed` holds, per `[[compare]]` entry and build, the PRG coverage flags of every
  frame that passed; `parity_failures` holds each failing frame with its build, the last
  jump before it (`synced_segment`, `synced_frame`: the columns keep an earlier name; and
  how many frames from there were pre-roll), where in the
  frame the core gave its verdict (`at`: a breakpoint's name or "the frame end"), the
  reason and that frame's flags; `parity_runs` holds, per
  entry, build and segment content, how a `dj parity` check of that segment went, so the next
  run skips it ([cli.md](cli.md#parity)); `parity_diffs` holds what differed on each failing
  frame (label, region, address, symbol, both sides' bytes), up to 100 per failure, with the
  count in all.

How many snapshots and previews it keeps is set by the `[cache]` table and its presets,
in `config.toml` or per machine in `.local/local.toml` ([config.md](config.md#cache-optional)).

## From the command line

```sh
dj verify [SEGMENT [--children]] [--accept] [--force]  # verify, filling in what the database is missing
dj cache fill [SEGMENT [--children]] [--force]        # fill it in without recording hashes
dj cache stats                                         # size, and how well pages share
dj cache gc                                            # drop what no segment uses
dj cache export [SEGMENT...] [--tag NAME] --out DIR    # the states checking them starts from
dj cache seed FILE...                                  # store such states, checked by hash
dj sql "SELECT ..."                                    # query it directly
```

- `verify` plays the segments that aren't verified ([playback.md](playback.md#status): their recorded hashes don't hold, or their content isn't stored yet), and writes the hashes they reach ([playback.md](playback.md#checking-hashes)). Running it again is nearly instant. `SEGMENT` limits it to one segment, `--children` adds those below it, and `--force` plays even what is stored.
- `cache fill` fills the database the same way but never writes a file, for scripts that only want the database. It records no hashes, so it doesn't wait for the parent of a segment that needs play: it plays those too, from wherever they start now.
- `cache stats` warns when the file is larger than `budget_gb`.
- `cache export` and `cache seed` carry the states that checking segments starts from to another machine, such as CI ([ci.md](ci.md#states-to-start-from)). A seeded state is stored like any other.
- `cache gc` deletes contents that no current segment uses (and snapshots of passes that never finished, for content no segment has now), then unused snapshots and pages, and compacts the file. It refuses while a dj-gui has the project open, since an unsaved edit's snapshots belong to content no saved segment has yet (the GUI keeps a `gui-<pid>.open` file in `.local/` while open); `--force` runs it anyway.
- `dj check` and `dj snapshot` take `--no-db` to run without the database.

### Views

The tables can change between versions. Queries from scripts and agents should use the
views, whose columns stay:

| View | One row per | Columns |
| --- | --- | --- |
| `v_first_hits` | ROM offset first run in a current segment | `segment_id`, `status` (`clean` when the segment's recorded hashes hold, else `dirty`: the half of its [status](playback.md#status) that the files give), `region`, `rom_offset`, `frame` (the first frame of that segment where it ran), `content` (the content key) |

```sh
dj sql "SELECT segment_id, status, frame FROM v_first_hits WHERE region = 'PRG' AND rom_offset = 0x1C3A ORDER BY status, frame"
```

"Current" means the saved segment files. `dj sql` brings the list up to date before each
query; `sqlite3` sees it as of the last time `dj` or the GUI opened the project. Edits not
saved yet aren't in it.

## In the GUI

The Project menu has **Verify all segments** and **Replay everything**. Verifying
plays, top down, the segments that aren't verified, and
[records their hashes](playback.md#recording-hashes) as unsaved changes (so it works with
edits open, and Save keeps the result). A verified segment is passed
over without playing. It carries on down the tree through changed endings, marking each
with **!**; segments below one that couldn't be verified are skipped. Drafts are verified
too, except those still open in an agent session. **Replay everything** plays every
segment again, stored or not, as a check after a core update, say. It is ordinary playback
in **List** end mode from frame 0 of the first root segment (or of the focused segment), so
it can be paused, watched and sped up (MAX is fastest); changed endings are marked **!**.
Right-click in the tree for **Verify this and below**. A verify shows every 4th frame in the
picture, with a progress bar and **Pause** and **Stop** in the status bar. Selecting,
seeking and playing wait until it ends. Segments finished before a stop stay stored.

The database also answers for hashes: whenever the GUI loads or reloads segments, a
segment whose recorded hashes don't hold, whose start is trusted, and whose current content has a stored
pass gets that pass's hashes [recorded](playback.md#recording-hashes) without playing
(as an unsaved change). A stored pass that ends differently from the file is left for a
real play, since a changed ending needs checkpoint hashes the database doesn't keep.

Playing fills the database too: a pass that runs a segment from frame 0 to its end without
a jump or an edit records its snapshots, previews, coverage and first hits when it
finishes, as verifying would. A pass broken by a jump back or forward, or an edit, keeps the
snapshots it took, since each is a valid state of that content. So verifying is only a
convenience, for what you haven't played.

A broken pass (one you jumped around in, then let reach its end) records the segment's
hashes but stores no pass, so the segment still needs play, with the reason "not played
here": a full pass or a verify plays it from frame 0 to its end, and then it is verified
and coverage counts it.

Whether a segment's current content is stored is part of its status: the tree's dot is
green (verified) only when it is, and a segment whose hashes hold but whose content isn't
stored shows as needing play, "not played here". **Use the local database** turns the
database off for this machine; the dots then go by the recorded hashes alone.

### Seeking and memory

- While a segment plays, the GUI keeps a snapshot in memory at the start of every 10th frame (sharing the capture with the database's where they fall on the same frame).
- A seek starts from the nearest snapshot at or before the target, from memory or from the database, whichever is nearer, then runs the core forward and draws only the last frame. With `diff_every = 60`, a seek anywhere is near instant.
- Selecting a segment starts from its parent's end snapshot in the database when the parent's recorded hashes hold, so deep segments open without playing the chain. The GUI also stores each segment's start snapshot, and the end snapshot of segments with children.
- Long seeks and loads run in slices, so the window stays usable, with a progress bar in the status bar. Selecting another segment cancels one.
- An edit drops the snapshots after the edited frame and redraws the current frame.
- Emulation > **Snapshot memory** (`max_memory_mb`, 512 MB by default) caps in-memory snapshots. Past it, the snapshots farthest from the playhead go first; frame 0 always stays, and anchors every 300 frames stay while they fit. An NES state is a few tens of KB, so NES never reaches it; it matters for cores with large states.
