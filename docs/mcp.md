# Agents and MCP

`dj mcp` serves a project to an AI agent over the [Model Context Protocol](https://modelcontextprotocol.io).
An agent can ask where code runs and trace it, find what isn't covered yet, drive the game
frame by frame, write inputs as segment text, and run search jobs. What it plays becomes
**drafts**: segments in `.local/drafts/` that join the project only when someone saves them,
so git stays the safety net.

The same queries are CLI commands with `--json` ([cli.md](cli.md)), for scripts and CI.

## Setting it up

Build `dj` ([install.md](install.md)), verify the project once (`dj verify`), then
add the server to the agent's client. For Claude Code:

```sh
claude mcp add decomp-dj -- /path/to/dj -C /path/to/project mcp
```

Or in a client's JSON config:

```json
{ "mcpServers": { "decomp-dj": { "command": "/path/to/dj", "args": ["-C", "/path/to/project", "mcp"] } } }
```

The ROM and core come from `.local/local.toml`, like every other command.

### What an agent may do

| `--allow` | Tools |
| --- | --- |
| `query` | Queries only: no core is started |
| `draft` (the default) | Also sessions, drafts, traces and jobs. Nothing in `segments/` changes. |
| `save` | Also `save_draft` and `new_root`, which write `segments/` (`new_root` also `blobs/`) |

Pass `--allow` on the command line, or set it per machine in `.local/local.toml`:

```toml
[mcp]
allow = "save"
```

## How it runs

There is no daemon. The agent's client starts `dj mcp`, and it exits when the client closes
its stdin. Anything that needs a core runs in a **worker**: a child `dj` process with one
core (a libretro core has global state, so one core per process). Workers read commands on a
pipe from `dj mcp` and exit when it closes, so they end with it even if it crashes; on Linux
they are also killed with it (`PR_SET_PDEATHSIG`).

- Each session is a worker. Up to 6 can be open; a session idle for 30 minutes is closed (its draft stays).
- Traces, `snapshot`, `save_ram`, `new_root` and `save_draft` share one more worker.
- A job runs its own workers, 4 by default.

Several `dj mcp` servers and the GUI can use one project at once. The database is in WAL
mode, and writers wait for each other for up to 10 seconds: a worker writes when it starts
(the setup and the current segments) and when a segment plays with recording on, such as
an ancestor that has no stored end state yet. Queries reopen the
project when a segment, symbol map, `config.toml` or the database changed on disk, so an
agent (or you) may edit those files directly between calls.

## Addresses

Every tool that takes an address accepts:

| Form | Meaning |
| --- | --- |
| `PRG:0x1F3A` | An offset in a ROM region |
| `0x1F3A` | An offset in PRG |
| `$C123` or `cpu:0xC123` | A CPU address, found through the symbol maps (the first bank that has it; the result notes others). Outside them, a NES ROM with at most 32 KB of PRG maps it directly, since that is too little to bank |
| `practiceDoClick`, `practiceDoClick+0x2b` | A symbol, optionally plus an offset |

Results are short by default: lists take `limit` (default 10) and return `next_cursor` when
there is more.

## Queries

| Tool | Returns |
| --- | --- |
| `xref(addr)` | Segments that run this code, best first (counting before not counting, shallow, early): the first frame that runs it, its depth, and the nearest stored snapshot |
| `coverage_summary()` | Instructions, blocks and functions covered, segments left out, the segments that add most |
| `gaps(sort, only)` | Functions with uncovered code. `sort=size` puts the most uncovered first; `sort=nearness` puts first those a covered branch skips. `only=never\|partial\|all` |
| `function(addr)` | Every block of one function: covered or not, the first segment and frame that runs it, where control goes next; its callers (direct calls, and jumps from other functions: JSR and JMP on the 6502, JAL and J on MIPS) and whether they run; the segments that enter it |
| `frontier(addr?)` | Covered branches and calls that lead into uncovered code, with the segments and frames that run that branch. For an address in uncovered code, the ways into its block; for a function never entered, its covered callers; with none, the largest across the ROM |
| `segments(filter?)` | The tree: id, title, parent, frames, status (`verified`, `needs play` or `changed`, as [`dj status`](playback.md#status) gives it), why (for one that needs play: `unrecorded`, `stale`, `waiting`, `not played here` or `no coverage`), poked, children |
| `blobs()` | The snapshots and save files in `blobs/` that root segments start from: file, kind, content hash, size and the segments that use each ([segments.md](segments.md#blobs)) |
| `parity_summary(compare?, limit?)` | Parity with a comparison core ([below](#parity)): instructions that ran, as parity, failed, failed with an older build or not checked; the functions with the most failed or unchecked code; the failures kept, newest first |
| `parity_failures(compare?, addr?, old?)` | The failures kept, newest first: segment and frame, where in the frame the core gave its verdict (`at`: its breakpoint's name, or "the frame end"), the last jump before it (`jump_segment`, `jump_frame`: the run that found it started there) and how many frames from there were pre-roll, the reason, and whether it failed with the build there is now. `addr` keeps those whose failing frame ran that code (a function's start: any of it); `old=true` only older builds', `old=false` only this build's |
| `gui_view()` | What the person is looking at in `dj-gui`, when they share it ([below](#the-gui)) |

### Without a symbol map

dj expects the project to bring its symbols ([coverage.md](coverage.md#symbol-maps)).
Without a `[[symbols]]` entry, `xref`, `coverage_summary` and the play tools work as
usual, `function` and `frontier` return an error that says how to add a map, and `gaps`
lists the runs of PRG bytes that no instruction that ran occupies, largest first (`sort` and
`only` don't apply), with a `note` saying so. These include data, such as tables and
padding. Which bytes an instruction occupies comes from the connector's operand flags; for a
core that sets none, it comes from 6502 instruction lengths (the `note` says so), and then
only NES ROMs work: on others `gaps` returns the same error as `function`.

Agents can also read the project directly: segment files, `config.toml`, symbol maps and
`report/` are plain text, and `dj sql` or `sqlite3` read `.local/cache.db` (query its
[views](database.md#views), whose columns stay, rather than its tables). Writing the
database directly isn't safe; everything in it can be rebuilt by verifying.

## Traces

| Tool | Returns |
| --- | --- |
| `trace(addr, segment?, frame?, before=20, after=120, frames_before=0, frames_after=0)` | Plays the best segment that runs the code (or the one given) from its nearest snapshot, with the connector's trace hook on, and returns the instructions around the first run: address, disassembly with symbol names, registers before each instruction, and the data it read (`r$0201=05`) and wrote (`w$0300=05`). The whole traced span, every frame of it, goes to `.local/traces/` |
| `calls(addr, limit=3, per_segment=3)` | For the best segments that run a function: each call in its first frame, with registers on entry and on return, instructions and cycles, the memory it read before writing it (its inputs) and what it wrote |
| `snapshot(segment, frame)` | Writes the core state there to `.local/snapshots/`, to load in another tool or debugger |
| `save_ram(segment, frame)` | Writes the game's save RAM (its battery save) there to `.local/snapshots/` as an `.srm`. An error when the game has no battery save |

```
$9884 JSR practiceDoClick  A:80 X:FF Y:00 S:FD P:85 w$01FD=98 w$01FC=86
>>> $98A0 LDA $04E4        A:80 X:FF Y:00 S:FB P:85 r$04E4=80
$98A3 CMP #$24             A:80 X:FF Y:00 S:FB P:85
$98A5 BCC $98C2            A:80 X:FF Y:00 S:FB P:05
```

Traces need a connector with the trace hook ([connectors.md](connectors.md#traces)):
Mesen's and Mupen64Plus's have it. On the N64 a line has no registers (the connector
doesn't trace them), addresses are 32 bits, and `labels` are keyed by the whole address:

```
$80005B98 sb v0, 0xB(a1)             w$8009EDCF=00
$80005BD0 jr ra
```

`calls` is 6502 only: it reads a call's inputs and results off the 6502's stack.

## Sessions

A session is a core parked at a point, in its own worker. Everything it plays is written to
its **draft**, so nothing played is lost and any moment can be saved.

| Tool | What it does |
| --- | --- |
| `open_session(from, frame?)` | From a segment: a new draft, either a child at the segment's end (the default) or, with `frame` inside the segment, an alternative that shares its first frames (stored snapshots get it there fast). From a draft: continues it, with the cursor at `frame` or its end |
| `step(frames=1, press?)` | Runs frames, pressing `press` ([buttons](#buttons): `["A", "RIGHT"]`, `P2 A` for port 2) for them and releasing afterwards |
| `step(until, max_frames)` | Runs at full speed until a [condition](#conditions) holds, or `max_frames` pass |
| `hold(buttons)`, `release(buttons?)` | Press until released; `release` with no buttons releases all |
| `play_text(text, frames, until?)` | Writes a chunk of segment body at the cursor and plays it. With `until`, stops after the first frame where the condition holds; the rest of the chunk stays in the draft past the cursor, and writing there cuts it |
| `values(watch)` | Reads [watched values](#watching-values) now, without running a frame |
| `screenshot()` | The picture after the last frame run |
| `read_memory(region, addr, len)` | Bytes of `RAM` (default), `SRAM`, `VRAM` or `BUS` (the CPU address space), as the core stores them |
| `poke(region, addr, bytes)` | Writes now and records a `[WRITE]` line, which makes the draft poked |
| `rewind(frame)` | Goes back without changing the draft; the session keeps a snapshot every 10 frames, so this is cheap |
| `branch(title?)` | Copies the draft up to the cursor into a new draft, to keep a point worth returning to |
| `close_session(keep?)` | Ends the worker. Its draft is deleted unless `keep=true`. A kept draft is played once more with recording on, so the local database has its coverage and end state: the GUI shows what it adds and records its hashes without playing it |
| `sessions()` | Open sessions with their drafts and frames |

Writing anywhere but the end of a draft (a press, `hold`, `poke`, `play_text`) cuts the
draft at the cursor first, the way recording over a tape does. Stepping inside a draft
without writing replays what is there.

Every step returns the frame, the inputs held, ticks, and **new coverage**: instructions that
no counting segment had run (and that this session hadn't yet), by function, such as
`{"instructions": 15, "in": ["practiceDoClick +14", "practice_menu +1"]}`. Pass
`screenshot: true` to any step to get the picture with the result.

### Conditions

`step(until=...)`, `play_text(until=...)` and `seek_goal` take a small expression language:

```
RAM:0x44 >= 2                    a byte of a memory region (RAM, SRAM, VRAM, BUS), as the core stores it
u16(RAM:0x10) > 1000             a value as the console's CPU sees it: u8 s8 u16 s16 u32 s32 f32
s32(RAM:0x1599A4) == 0x22        (No Mercy: player 1's action state)
ran(practiceDoClick+0x2b)        that code ran as an opcode since the call started
frame >= 300                     frames since the call started
tick >= 12                       game logic ticks since the call started
RAM:0x44 == 2 && !(RAM:0x45 & 0x80)
```

Operators, loosest first: `||`, `&&`, comparisons, `|`, `&`, `+ -`, prefix `!` and `-`.
Numbers are decimal or `0x` hex. Values are whole numbers: `f32` is rounded down, so
`f32(...) >= 100` means what it says, and `f32(...) > 100` means at least 101.

**Ticks.** `tick` counts the project's logic ticks ([`[tick]`](config.md#tick-optional)):
the calls to the game's per-tick function. It is the clock to time inputs by in a game whose
logic doesn't run once a frame: No Mercy runs a tick every two frames in a quiet singles
match and slower with four wrestlers, so `step(press=["B"], until="tick >= 12",
max_frames=60)` holds B for twelve of the game's ticks whatever the speed. A project with
no `[tick]` gets an error that says so. Every call that runs frames also returns
`ticks_run` when the project counts ticks.

**Typed reads and byte order.** A typed read takes the console's address within the region
and reads in the console's byte order, through however the core stores the region. Most
consoles dj plays are little-endian and their cores store bytes in order, so there it is
plain little-endian. Two cores keep `RAM` in words of the host's byte order instead:

| Core | `RAM` | A typed read |
| --- | --- | --- |
| Mupen64Plus-Next | The N64's RDRAM by physical address, in 32-bit words | Big-endian. `RAM:` offset = the KSEG0 address minus `0x80000000`: `s32(RAM:0x1599A4)` is the word at `0x801599A4` |
| Genesis Plus GX | The 68000's 64 KB, in 16-bit words | Big-endian, at the 68000's address minus `0xFF0000` |

A bare byte (`RAM:0x44`), `read_memory`, `poke` and `[WRITE]` lines stay in the core's
order: on those two cores, on a little-endian machine, the console's byte `A` is stored at
`A ^ 3` (N64) or `A ^ 1` (Genesis). Use `u8(...)` for a byte at the console's address.
Until typed reads came in, `u16(...)` read two stored bytes little-endian on every core.

### Watching values

`step`, `play_text`, `rewind`, `hold`, `release` and `values` take `watch`: expressions to
read once the call is done, returned as `values`. Give names to expressions, or a list (each
expression is its own name):

```json
{"frames": 20, "press": ["RIGHT"],
 "watch": {"state": "s32(RAM:0x1599A4)", "x": "f32(RAM:0x159A8C)", "z": "f32(RAM:0x159A94)"}}
```

returns, with the usual frame and inputs held,
`"values": {"state": 1, "x": -144.71, "z": 199.63}`. `f32` keeps its fraction here; every
other value is a whole number. Expressions are as in conditions, without `ran(...)` or `tick`. A bot
that reads the game's state every few frames needs one call per decision this way, not two.

### Buttons

`press`, `hold` and `release` take buttons by name, tried in this order:

1. The project's labels (`[[ports]]` in `config.toml`, [config.md](config.md#naming-the-controls)):
   on an N64 project `A`, `B`, `Z`, `L`, `R`, `C Up`, `C Down`, `C Left` and `C Right`. A label on a
   stick's direction pushes the stick all the way (`C Up` is `P1 ANALOG RIGHT Y -32767`).
2. A joypad button as libretro names it: `A`, `B`, `UP`, `START`.
3. A whole input without its value: `JOYPAD B`, `ANALOG RIGHT Y-`, `ANALOG LEFT X` (all the
   way right).

So on an N64 project `A` is the N64's A button (libretro's `B`), and `JOYPAD A` is libretro's
`A`, which the core doesn't read. `P2 C Up` is port 2. The draft records libretro's names, as
every segment does.

`max_frames` is required for every call that runs until a condition. Reaching it is a normal
result, not an error: the call returns where it stopped, `condition_met: false`, the values
each memory reference took (first, last, min, max), and for a comparison with a number, the
closest it got (`closest_distance`). Deciding when a goal is reached is otherwise the agent's
job, from screenshots and memory reads; conditions are for running at full speed between looks.

## Drafts

A draft is an ordinary segment file in `.local/drafts/`, with a few extra `draft-` header
fields (where it came from, a note, a condition it was searched for). The GUI shows drafts
in the tree as unsaved segments ([below](#the-gui)). They are not counted in coverage or
`xref` until saved (`dj summary` shows what they would add), and `dj verify` skips them.

| Tool | What it does |
| --- | --- |
| `draft_from_text(text, parent?, frames?, title?, note?)` | Takes a whole segment file, or body lines plus `frames` under `parent` (a segment or draft; none for a root). Plays it in a new session and returns the session, end frame and new coverage. Mistakes come back with the line number |
| `append(draft, text, frames)` | Adds a chunk at the end: body lines numbered from the chunk's start, and how many frames it lasts (so no trailing wait lines). Plays only the new frames. Build long segments this way: write 300 frames, look, write the next 300 |
| `truncate(draft, frame)` | Cuts a draft back, to retry a chunk |
| `drafts()`, `draft(id)` | List them, or read one's text |
| `discard_draft(id)` | Deletes it |
| `save_draft(id, title?, parent?)` | Needs `--allow save`. Plays the draft once with recording on, writes its hashes, and moves it to `segments/` as a normal segment file (so it is a normal diff in git, undone with `git restore` or `rm`). A draft whose parent is a draft waits for that one to be saved first |
| `new_root(from, frame?, start?, title?, frames=600, name?)` | Needs `--allow save`. Makes a root segment that starts where segment `from` is at the start of `frame` (default: its end), and saves it with its blob ([a root from a snapshot](editing.md#a-root-from-a-snapshot)). `start: "snapshot"` (the default) starts from the core's state there, with the inputs held and the devices plugged in carried onto frame 0; the reply carries the note on what a snapshot holds unless the project is marked shareable. `start: "save"` powers on with the game's save RAM as it is there and copies nothing else. The new root's own hashes are recorded the first time it is played (`dj verify`) |

Text uses the segment body format ([segments.md](segments.md#input-lines)):

```
0  P1 JOYPAD DOWN 1
20 P1 JOYPAD DOWN 0
30 P1 JOYPAD A 1
34 P1 JOYPAD A 0
```

Held inputs carry across chunks, as they do within a segment, and a later chunk can release
them. A draft built this way saves as the text the agent wrote, plus hashes.

When `dj mcp` exits with sessions still open, drafts that played anything are kept (with a
note) and empty ones are deleted.

## Jobs

Jobs search in the background, across several workers, and leave their results as drafts.

| Tool | What it does |
| --- | --- |
| `fuzz(from, frame?, max_frames, seconds=120, workers, chunk=120, buttons?, max_drafts=20, seed?)` | Random joypad input from a segment or frame. A chunk that runs code nothing had run is kept and saved as a draft titled by what it reached (`fuzz: +25 in practiceDoClick (20), doStateNewLevel (3)`); other chunks are undone and tried again. A worker that keeps failing sometimes keeps a chunk anyway to get somewhere new, and starts over when its draft grows too long |
| `seek_goal(from, condition, frame?, max_frames, ...)` | The same search, climbing toward the condition: a chunk is kept when it brings a comparison closer, or reaches new code when closeness can't be measured. The input that gets there becomes a draft titled `goal: ...` |
| `parity_check(segment?, segments?, tags?, children?, compare?, again?)` | Checks segments against a comparison core, as `dj parity check` does: one `segment`, several `segments`, or those with any of `tags` ([below](#parity)) |
| `parity_rerun(ids?, compare?)` | Plays failures again with the comparison core's build now: these ids, or every failure from an older build |
| `parity_clear(ids, compare?)` | Forgets failures by id, as `dj parity clear` does. Runs no core |
| `parity_core(compare?)` | What the comparison core is, as `dj parity core --json` says: `sync`, whether it follows `[WRITE]` lines, its pre-roll, its build, and its breakpoints, each with `region_known`. Loads the core in a child process |
| `parity_explain(id, compare?, frames_back?)` | Plays one failure again with the original traced; returns what differed and, for each value with an address, the original's last instruction that wrote it (function, CPU address, instruction, frame). Waits for the replay rather than being a job |
| `job_status(job?)` | Frames played, attempts, seconds it has run (they stop counting when it ends), new instructions, drafts made (most new code first), the closest a goal got, `error` and `workers_failed`, and the status: running, goal reached, finished, stopped, failed |
| `job_stop(job)` | Stops it; its drafts stay |

`max_frames` (frames across all workers) is required, and `seconds` caps the wall-clock
time, at most an hour. The search stops within a frame of that time, even inside a chunk,
and keeps what the chunk played. Getting a worker to the starting point comes first and
isn't interrupted, so a start far from any stored snapshot can take longer than `seconds`.
`job_stop` takes effect between chunks.

A worker that dies doesn't stop the others, since each searches on its own. `job_status`
shows `error` (the first failure) and `workers_failed` straight away, and the job ends as
`finished: budget used, on the workers left (1 of 4 died)`. A goal reached or `max_drafts`
stays the status even if a worker died along the way. With no worker left, the job is
`failed: 4 of 4 workers died`.

START and SELECT are pressed rarely, since they pause and leave menus;
pass `buttons` to choose others. A `seed` makes a run repeatable on one worker.

## Parity

With a comparison core (a `[[compare]]` entry: the decomp built as a libretro core, see
[connectors.md](connectors.md#comparison-cores)), an agent can see where the decomp matches
the original game, and check more of it. The results are the ones `dj parity`
and dj-gui's Check parity keep ([cli.md](cli.md#parity), [gui.md](gui.md#parity)).

- **Reading** (`--allow query`): `parity_summary` and `parity_failures` (above). `function`
  adds each block's `parity` per comparison core with results (`parity`, `untested`,
  `failed_older_build` or `failed`: the worst of its instructions that ran), and `gaps` adds
  each function's counts. `compare` can be left out when the project has one comparison
  core. A core whose library isn't on this machine is left out of `function` and `gaps`, since
  its build can't be known.
- **Checking** (`--allow draft`): `parity_check` and `parity_rerun` are jobs. Each runs
  `dj parity check` or `rerun` as a child process, so a comparison core that crashes or hangs is handled as on
  the command line. `job_status` gives frames checked, the segments (or failures) done so
  far with how each went (failed ones listed first), and the totals at the end. Its status
  ends as `finished: nothing failed`, `finished: frames failed`, `stopped` or `failed` (with
  `error`). `job_stop` stops it.
- **Explaining** (`--allow draft`): `parity_failures` lists the first 10 things that differed
  for each failure (`diffs`, with `diffs_total`), labelled when the comparison core names them.
  `parity_explain` runs `dj parity explain` ([cli.md](cli.md#parity)) and returns its JSON:
  `outcome` (`failed`, `earlier` or `passed`), `diffs` each with a `writer` or a `note` saying
  why there is none, `ran` (the functions the frame ran) and a `hint`. A writer the original
  has is the function to match in the decomp; a `note` that it wasn't written in the frames
  traced means trying a larger `frames_back`.

## The GUI

`dj-gui` works alongside agents through files in `.local/`, so the two need no connection.
It is off until you turn on **MCP > Enable MCP**, which is remembered for the project on
that machine (`[mcp] gui` in `.local/local.toml`). The right of the status bar shows the
state: `MCP off`, or the number of agent sessions running, and whether you are following one
or sharing your view.

- **Drafts** appear in the tree as unsaved segments (yellow italics), marked `agent` (and the session they are open in). They are part of the editor's tree like your own unsaved work: playing one to its end records its hashes, Verify all segments verifies it, the Functions tab shows what it adds, and **File > Save** moves it into `segments/` with any edits you made. **Delete** removes one (its file goes when you save), and undo brings it back. A draft still open in an agent session is light blue and read-only, stays a draft when you save, and isn't recorded into; right-click it to **Follow session**, or **Take over** to have the session let go of it (it closes at the agent's next call, keeping the draft) and make it yours.
- **MCP > Follow an agent session** lists running sessions (`dj mcp` publishes them in `.local/mcp/`). Following one shows its draft at the agent's frame as it plays, with its inputs filling the piano roll. **Stop following** takes the view back.
- **MCP > Share my view with agents** writes the segment and frame you are on to `.local/mcp/gui.json`, which the agent reads with `gui_view`. Ask it to look at what you're looking at, or to take it from there: it opens a session at that point, and you can follow it.
- **MCP > Show agent drafts** hides or shows them.

## Limits

- Buttons are joypad buttons, labelled inputs and stick directions pushed all the way; a stick at any other position, and other devices (mice), go through `play_text` with segment lines.
- Fuzzing and goal searches press joypad buttons at random; they know nothing about the game.
- Traces are for the 6502 (Mesen), the 65816 (Mesen-S), MIPS (Mupen64Plus), the SM83 (SameBoy: RGBDS syntax, registers A and F) and the 68000 (Genesis Plus GX); the mGBA connector has no trace hook. 65816 lines show the low bytes of A, X, Y and S. The MIPS disassembly covers loads, stores, jumps, branches and integer arithmetic, and prints the rest as `.word`. The 68000's covers every instruction, from the four bytes a trace keeps of each: an operand after them (an absolute long address, say) shows as `…`. `calls` is 6502 only.
- The GUI follows and shares through files, a second or so behind. It can't hand its own running core to an agent; the agent opens its own session at the same point.
- On Windows, workers end when `dj mcp` closes their pipe, but there is no job object yet to end them if it is killed. Windows hasn't been tried.
