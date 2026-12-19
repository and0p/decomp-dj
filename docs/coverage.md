# Coverage

Which parts of the ROM the project's segments run, rolled up into functions and basic
blocks when a symbol map is given. Coverage is not part of the shared files: each machine
works it out by playing the project.

A project tracks coverage only if it asks to. One that plays the game to reach its states
(for dynamic analysis, or to test a port against the original) needs none, and has none.

## Turning it on

A project tracks coverage when it has a `coverage.toml` next to `config.toml`. With the
file, dj gathers what each segment runs as it plays, keeps it in the local database, and
shows it: the map in the GUI, and `dj summary`, `gaps`, `function`, `frontier`, `xref` and
`annotations`. Without it, nothing is gathered or stored, the GUI shows no map, and those
commands say the project tracks no coverage.

| To | Do |
| --- | --- |
| Turn it on | `dj coverage on`, or **Project > Track code coverage** in the GUI. `dj init --coverage` makes a project with it, and so does `--symbols` (a symbol map is for coverage). On a terminal, `dj init` asks. |
| Turn it off | `dj coverage off`, or untick it in the GUI. That removes the file, so it is refused while the file holds annotations: delete it yourself if you mean to lose them. |
| See which | `dj coverage` |

The file is meant to be committed, and is the same for everyone: `.local/local.toml`
doesn't override it. It can be empty. What it may hold:

```toml
regions = ["PRG"]            # gather only these of the core's regions
include = ["audio.toml"]     # more annotations, in files of their own

[[unreachable]]              # annotations: see below
range = "PRG:0x018C-0x0197"
why = "two-player mode"
```

| Key | Default | Meaning |
| --- | --- | --- |
| `regions` | all | The connector's regions to gather coverage of, by name (`dj init` lists them). Leaving out one with no code in it saves the pass over it every frame: on the N64 the code runs from `RDRAM`, and the 32 MB `ROM` region never has any. A report says so if the list leaves out the region the code runs in. |
| `include` | none | More files of `[[unreachable]]`, `[[data]]` and `[[function]]` entries, by their paths from the project's folder, read after `coverage.toml`'s own. For a project with too many to keep in one file. |

Segments played while the project had no coverage are stored without it. Once it is on,
**Verify all segments** (or `dj verify`) plays those again to gather it; until then they need play; so does playing them in the GUI.

Symbol maps stay in `config.toml` (`[[symbols]]`), where a machine can override where a
map is in `.local/local.toml`. Adding one to a project turns coverage on.

A project from before `coverage.toml` that has symbol maps or an `annotations.toml` still
has coverage, with a warning. `dj upgrade` writes its `coverage.toml`, taking
`annotations.toml`'s entries (and comments) into it. It never turns coverage on: for a
project with neither, it says so if the local database holds coverage, and `dj coverage on`
is what writes the file.

## How it is recorded
Coverage is not part of the shared files. Players record it locally while
segments run, through a per-core **coverage connector** (see
[connectors.md](connectors.md)). The connector reports executed locations as
**offsets into the ROM image**, never CPU addresses, because bank switching
maps different ROM bytes to the same CPU address.

For each segment, the player stores which ROM bytes ran as an instruction's
first byte (opcode) and which ran as operands, during that segment's own frames
only. Ancestors' frames are not counted again.

It keeps this in the local database (`.local/cache.db`, see [database.md](database.md))
keyed by the segment's **content key**, so the totals always describe the
current files: a report counts only verified, saved segments (their recorded hashes hold and their current content has
been played here), and says how many needed play, were unsaved (drafts, on the command line) or not
played yet. Each segment also
records the frame at which each ROM byte first ran in it, which answers "which
segment reaches this code, and when".

## Unreachable code

`coverage.toml` lists ROM ranges that no input can reach (dead
code, debug paths) as `[[unreachable]]` entries, each with a `why`
([config.md](config.md#coveragetoml)). It is version controlled. Instructions and
blocks inside them are left out of the totals. The same file marks bytes that aren't code
(`[[data]]`) and names or resizes functions (`[[function]]`). `dj annotations` lists
the entries and fails when a range that was said not to run did.

## Symbol maps

Coverage rolls up into basic blocks and functions when a symbol map is given. Bring your
own: dj doesn't find functions itself (no static analysis beyond splitting the functions
you name into instructions and blocks). Without a map, coverage counts the opcode bytes
that ran, and the queries that need functions (`function`, `frontier`, `gaps` by function)
say how to add one. These formats are read:

- `ca65-dbg`: the `.dbg` file from the cc65 linker (`ld65 --dbgfile`). Each
  `.proc` scope becomes a function, and so does each top-level label in a
  segment whose name contains `CODE`, up to the next label. `rom_header`
  (default 16, the iNES header) is subtracted from file offsets to get PRG
  offsets.
- `csv`: one function per line, `name,region,offset,size[,cpu_addr[,file]]` (numbers in
  hex). `file` is where the function's code lies in the ROM file, for code that runs from a
  copy in RAM (N64: region `RDRAM`, offset = VRAM - 0x80000000). `scripts/func_toml_to_csv.py`
  makes one from `[[func]]` TOML symbol files and the decomp's segment layout.
- `splat`: splat's `symbol_addrs.txt`, the symbol list N64, PS1 and GameCube decomps
  edit as they name functions: `name = 0x80001234; // type:func rom:0x1234 size:0x40`.
  Every entry with a `rom:` offset counts, unless its `type:` is something other
  than `func` or it says `ignore:true`. The address becomes the CPU address.
- `mesen-mlb`: a Mesen label file, as Mesen's debugger writes it while you name
  things: `P:1F3A:name[:comment]`, or `NesPrgRom:1F3A:name` from Mesen 2. Offsets
  are already relative to PRG. Only single-address PRG ROM labels count; ranges
  (`P:0200-020F:table`) are data.
- `ld-map`: a GNU ld map file (`-Map=`) from building the decomp. Symbols in input
  sections named `.text*` are functions. The ROM offset is the symbol's address moved
  from its output section's address to the section's `load address` (the `AT()` that
  decomp linker scripts use for ROM placement).
- `elf`: the ELF the decomp builds, 32- or 64-bit. Its `STT_FUNC` symbols are functions,
  with their sizes. The ROM offset is the address moved from the program segment's
  virtual address to its physical (load) address.

Formats that give no size (`mesen-mlb`, `ld-map`, and `splat` entries without
`size:`) run each function up to the next symbol. That can include data between
functions, which then counts as uncovered code, so totals from label-only formats run
lower than from formats with real sizes. A `[[data]]` entry in `coverage.toml` carves such data out.

Where each map's offsets land in the ROM is set per entry with `rom_header`, `region` and `cpu_base` ([config.md](config.md#symbols-optional-repeatable)).

A project can list several symbol maps. Where two describe the same bytes, the first one
listed wins, so a linker map can come first and a hand-edited `symbol_addrs.txt` can fill
in what isn't matched yet. `dj init --symbols FILE` picks the format from the file's
name and names the file by its path from the project's folder, without copying it. Functions are rolled up in the connector's code region (`PRG` on the NES, `RDRAM` on
the N64), by the decoder for its instruction set: 6502, MIPS (`mips3`), ARMv4T (`armv4t`), 65816, SM83 (`sm83`, the Game Boy) and the 68000 (`m68k`) so far. For the SM83 a block ends at `JR`, `JP`, `RET` and `RETI` (conditional ones fall through); `CALL` and `RST` are calls.

The player splits each function into instructions and basic blocks by a linear sweep
from its start, the same for every instruction set: a block ends after a branch, jump,
return or stop (and its delay slots), and one starts at every branch or jump target inside
the function. Calls don't end a block. A block counts as covered when its first instruction
ran. Data placed inside a function's range can confuse the sweep; `[[data]]` entries keep
it out. The callers list holds every direct call, and every jump that leaves the function
(a tail call); a jump back into the same function is a loop, not a caller.

For 6502 code a block ends at a branch, `JMP`, `RTS`, `RTI`, `BRK` or `KIL`; `JSR` is a
call.

For MIPS the words are read from the ROM file at each function's `file` offset (a `.z64`
ROM, big-endian). A block ends after the delay slot of a branch or jump, and at `break` and
`eret` (which have none); `jr $ra` and `eret` return, other `jr`s are indirect (jump
tables); calls (`jal`, `jalr`, `bal` and the other linking branches) don't end a block,
and their targets feed the callers list. On the N64,
overlays share addresses: code that ran at an overlay's addresses is credited to whatever
the symbol map names there, whichever overlay was loaded ([.agents/_archive/CONNECTOR_PLAN.md](../.agents/_archive/CONNECTOR_PLAN.md)).

For ARMv4T (the GBA's ARM7TDMI; `armv4t`) a function starts in the mode its first
instruction ran in (the connector's mode bits), else the one its symbol says: bit 0 of an
ELF symbol marks Thumb code. Every ARM instruction can be conditional, so a conditional
return (`bxeq lr`, `popne {..., pc}`) ends a block and falls through. Anything that writes
the PC ends a block: `B`, `BX`, `MOV pc`, `ADD pc` (jump tables), `LDR pc` and `LDM` or `POP`
with the PC; `BL` and `SWI` are calls. Literals loaded PC-relative (`ldr r0, [pc, #n]`)
from further on in the function are skipped like data, so literal pools aren't read as
code, and `bx pc` switches the sweep to ARM at its target. The `mov lr, pc; bx rN` call idiom
reads as a jump. An ARM ELF also marks data inside code with `$d` mapping symbols (literal
pools, jump tables, a cartridge header): those ranges count as data, as `[[data]]` entries
do, without writing them in coverage.toml. The mGBA connector reports `armv4t`
([connectors/mgba](../connectors/mgba/README.md)); coverage rolls up its `ROM` region, so
code a game copies to IWRAM or EWRAM is flagged there but not counted in functions yet.

For the 65816 (the SNES; `65816`) an immediate is one or two bytes by the register widths.
A function starts in the widths its first instruction ran with (the connector's mode bits),
else both 8-bit, and the sweep follows `REP` and `SEP`; widths changed any other way
(`PLP`, a callee) aren't followed. `JSR`, `JSL` and `JSR (abs,X)` are calls; `RTS`, `RTL` and
`RTI` return; `BRK` and `STP` stop. Branches and `JMP` stay in the instruction's bank, so a
symbol map's addresses are 24 bits (`$018000`). The Mesen-S connector reports `65816`
([connectors/mesen-s](../connectors/mesen-s/README.md)); coverage rolls up its `ROM`.

## Gap lists

Coverage can be exported as a gap list (functions and blocks no segment
reaches) to show collaborators where help is needed.

## From the command line

```sh
dj summary  [--segments]                    # totals, what was left out, the segments that add most
dj xref     ADDR                            # which segments first run it, at which frame
dj gaps     [--sort size|nearness] [--only never|partial] [--csv FILE]
dj function ADDR                            # blocks, callers, segments that enter it
dj frontier [ADDR]                          # covered branches into uncovered code
dj snapshot SEGMENT FRAME --out FILE        # the core state there, to start a trace from
```

- `summary` reads the local database, not the files: it counts only verified segments, and lists how many needed play because their hashes don't hold and how many only because their current content hasn't been played here. Drafts are left out, with what they would add once saved; so is what segments that need play ran the last time each played. Run `dj verify` first ([database.md](database.md)). `--segments` adds a row per segment (what it ran, what no segment above it ran, what only it ran, its ticks) and the smallest set of segments that keeps all the coverage.
- `gaps --csv FILE` writes one row per uncovered block, for collaborators.
- `xref` (also `where`) takes an address (`PRG:0x1234`, `0x1234` for a PRG offset, `$C123` for a CPU address, or a symbol, optionally `name+0x10`) and lists the segments where that code first runs, best first, with the frame and the nearest snapshot. `snapshot` then writes the core state at that frame, to start a trace from.
- `gaps --sort nearness` puts first the functions whose uncovered code a covered branch skips: the cheapest to reach. `frontier` lists those branches with the segments and frames that run them; given an uncovered address, it lists the ways into its block. Both need a symbol map; without one, `gaps` lists the uncovered PRG byte ranges instead (from the connector's operand flags, or on a NES ROM from 6502 lengths when the core sets none), largest first, and `function` and `frontier` say how to add a map ([mcp.md](mcp.md#without-a-symbol-map)).
- Every query takes `--json`, `--limit` and `--cursor`. An agent gets the same queries, and can trace and play too, through [`dj mcp`](mcp.md).

## In the GUI

**Coverage map.** Always at the bottom of the left sidebar, whatever the tab; drag its top
edge to resize it. There is one square per function in ROM order (about 1,024 equal slices
of PRG without a symbol map), so a square never moves as coverage grows. Tabs over it choose
what it shows: **Hide** (first; only the tabs), **Combined** (at launch: coverage, with
parity's purple, orange and red over it once a comparison core is loaded), **Coverage** and
**Parity** ([gui.md](gui.md#parity)). The colour key under the map lists only the colours some square
shows. The function list's squares use the same colours. The coverage colours, in order of
precedence where several segments run the same code:

- **Green:** run by a verified, saved segment. Counted. A square goes from grey to green as more of the function is covered.
- **Yellow-green:** pending (the key says "pending: not counted yet"): run by an unsaved segment (your edits, hashes recorded but not saved, or an agent's draft), by the pass being played, or by segments that need play the last time each played (found in the database, without playing anything), and by no segment that counts. A segment counts once it is verified and saved. Code a counted segment already runs is just green.
- **Grey:** never run. **Blue:** all of it is unreachable or data in [coverage.toml](config.md#coveragetoml); the key calls both "unreachable".

The totals show the two kinds of pending code apart, in the same colour ("+N unsaved", "+N once verified").
Clicking a square opens that function in the Functions tab.

**Live coverage.** While a segment plays, every square whose code runs glows and fades over
half a second, so code that runs every frame stays lit. Code that runs while playing but
that no counted segment runs is new: yellow-green on the map and the bars, with a white
outline on squares that gain some, and counted as "+N new in this segment, ..." with what it
still needs to count: "counted once saved" (verified, with unsaved changes), "counted once
the segment is verified" (saved, but it needs play: the tree's dot says why, for example
that the database has no pass of the file as it is now, after it was edited outside dj-gui
or played with another core build) or "counted once verified and saved". Saving only
clears the first. The count covers what the selected segment runs that no counted segment does: in
the play now, and in its last full pass if it is unsaved, so it stays the same once the
pass reaches the end and is recorded in the database ([database.md](database.md#in-the-gui)).
The live part starts again when you select or edit a segment, undo or redo a change to it,
and when playback continues into a child. It counts towards the project once the segment
is verified and saved. The counted part (from the
database) isn't worked out again while playback runs or a recording key is held: an edit
made then, such as the first frame a recording changes, updates it once playback stops, so
the picture never pauses for it. The snapshots of a pass that such an edit cuts short are
written to the database then too.

**Functions tab.** The project's coverage from the local database, the same numbers as
`dj summary`, and a function list that sorts by ROM order, most uncovered, least covered or
name. Click a row (or a square on the map) to see the function's uncovered blocks and the
segments where it runs, each with the first frame it runs there; click one to go to that
segment and frame. The line reads "Runs in N segments; nearest the top: <segment>, from
frame F", naming the best one (counting before not counting, then the shallowest segment, then the
earliest frame, the order `xref` uses); "All N" opens every one in a scrolling list, with a
filter by segment title when there are more than 20. The
report reads the segments in the editor, saved or not, so deleting an unsaved segment takes
its coverage with it. It is rebuilt after any edit, undo, save, finished pass or verify, which takes milliseconds at NES
sizes. Coverage needs the local database to be on (Project > Use the local database).

With no symbol map, the totals count opcode bytes and the function list is replaced by a
short panel: the formats above, where to get each, an example `[[symbols]]` entry, and
**Add symbol map…**. That picks a file, takes the format from its name (`.dbg`, `.mlb`,
`.map`, `.elf`, `.csv`, `symbol_addrs.txt`; anything else is refused, so add the entry by
hand), appends a `[[symbols]]` entry to config.toml that names the file by its path from the
project's folder (nothing is copied, and the rest of the file stays as written) and rebuilds the coverage.

**Tree badges.** In the Segments tab, "+N" after a segment is how many instructions only
that segment runs.

## Limits

- Two cores have connectors: Mesen (NES) and Mupen64Plus-Next (N64, first version).
- Block and function rollup decodes the 6502, MIPS (`mips3`), ARMv4T (`armv4t`), the 65816, the SM83 and the 68000 (`m68k`), in the connector's code region (`PRG`, `RDRAM`, and `ROM` on the GBA, the SNES, the Game Boy and the Mega Drive); code that runs from the GBA's IWRAM or EWRAM isn't rolled up. Other CPUs get raw opcode-byte counts until their decoder is added.
- N64: code that ran at an overlay's addresses is credited to whatever the symbol map names there, whichever overlay was loaded.
