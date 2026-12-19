# Concepts

decomp-dj keeps a **project**: a tree of plain-text input **segments** that drive a
libretro core from power-on (or from a saved starting point) into every situation a game
can reach. A project is what people share. Everything else (snapshots, coverage,
previews) is derived locally by playing it.

## Terms

These are the working terms. The docs, the GUI, the CLI's help and the code use them.

| Term | Meaning |
|---|---|
| **Project** | One game's folder: `config.toml`, the segments in `segments/`, blobs, symbol maps and, if it tracks coverage, `coverage.toml`. It is what people share and keep in version control. Local data lives in its `.local/` folder. (Formerly "collection".) See [segments.md](segments.md#project-layout). |
| **Segment** | One `.segment` file: inputs by frame, metadata and a parent link. The hashes that playing it reached are kept beside the segments, in `segments.lock` ([segments.md](segments.md#the-lock-file)). It is one entry in the GUI's sidebar tree. (Formerly "replay", and "node" in the GUI.) |
| **Root segment** | A segment with no parent. It starts from power-on, or from an SRAM or snapshot blob. (Formerly "trunk".) |
| **Child segment / children** | Segments that start where their parent ends. A segment with no children is a leaf. |
| **Snapshot** | A serialized emulator state, more or less a "save state". It may leave out memory that doesn't help the tools. |
| **Diff** | A patch from one snapshot to a later one, storing only what changed. |
| **Save** | Only the game's own saves: SRAM, memory cards and cartridge save chips. Never an emulator save state. |
| **Marker** | A named point in a segment: an `[EVENT]`, or another line the GUI shows in the marker lane (writes, resets, device changes). |
| **Macro** | Future: anything an author can script, for example RNG manipulation or pokes, kept locally and referred to by name. |
| **State hash** | A hash of the game's memory that says "where the game is" without shipping memory. See [playback.md](playback.md#state-hashes). |
| **Status** | The one answer tools give to "has this machine played this exact content, and did it end as recorded?": **verified**, **needs play** or **changed**. Worked out from the hashes in the project's lock file and the local database, never stored. See [playback.md](playback.md#status). |
| **Verified** | The segment's recorded hashes hold (it has an end hash, it starts where its parent ends, and so on up the tree), and this machine has a full pass of its current content that ended as recorded. With no local database, only the first half can be known. |
| **Needs play** | Nothing here says how the segment ends now. The reason is one of: **unrecorded** (no end hash yet, as after an edit), **stale** (it starts where its parent no longer ends), **waiting** (a segment above it needs play first) or **not played here** (its hashes hold, but this machine has no full pass of its current content, as after a fresh clone, a core update or an edit made elsewhere). Whatever the reason, playing it to its end settles it, so it mostly clears itself; **Verify all segments** (or `dj verify`) does it for the whole tree. |
| **Changed (!)** | A pass ended differently from what is recorded: the editor holds an end hash, not saved yet, that differs from the one saved, or the last full pass on this machine ended differently from what is recorded. The one status a person decides: whether the change was intended. Saving (or `dj verify --accept`) keeps the new ending; undo takes it back. |
| **Unsaved** | Anything in the editor not written to `segments/` yet: your edits, hashes recorded by playing, and agent drafts. Only saved segments count towards coverage. File > Save is the one way something becomes part of the project. |
| **Draft** | An unsaved segment an agent wrote, in `.local/drafts/`. The GUI shows it like any unsaved segment, marked "agent"; Save moves it into `segments/`. See [mcp.md](mcp.md#drafts). |
| **Local database** | A cache in `.local/cache.db` of facts worked out by playing: snapshots, previews, coverage and first hits, filed by content key. Any full pass fills it, whether watched in the GUI, verifying or an agent's. It can always be deleted and rebuilt. See [database.md](database.md). |
| **Verify (the action)** | Play the segments that aren't verified, recording the hashes they reach and filling the database. (Formerly "clean"; `dj clean` still runs it.) See [database.md](database.md#in-the-gui). |
| **Content key** | A hash of a segment's setup, start state and the lines that can change what the game does (inputs, writes, resets, device changes; not events or screenshots). Derived data in the local database is filed under it. |
| **Baseline** | The project's reference core (the original emulator) and the results it produces from the inputs. Also called the oracle. There is one per project, and it rarely changes. |
| **Comparison core** | Any other core played against the baseline with the same inputs, usually a decomp built as a libretro core, but possibly another emulator. Working name; "candidate" is another option. A project can list more than one. |
| **Coverage connector** | A small patch to a core that reports which ROM bytes ran. See [connectors.md](connectors.md). |
| **Coverage** | An instruction or block counts as covered when at least one verified, saved segment executed it. Other segments don't count, though the GUI shows what they would add as pending. |
| **Uncovered** | In the ROM, not executed by any verified, saved segment, and not marked unreachable. This is where the next segments should go. |
| **Parity** | A comparison core matched the baseline every time the baseline executed an instruction or block. If parity hasn't been checked, a covered block stays covered. |
| **No parity** | A comparison core has been shown to differ from the baseline at an instruction or block. |
| **Unreachable** | An instruction or block that is in the ROM but has been determined to be unreachable. Listed in `coverage.toml` as `[[unreachable]]` entries, in version control. See [coverage.md](coverage.md#unreachable-code). |

## Colors

The GUI, reports and any export use the same colors:

| Color | Meaning |
| --- | --- |
| Green | Covered, and a verified segment (the same green) |
| Yellow-green | Pending coverage, not counted yet: run by an unsaved segment, by the pass being played, or by segments that need play the last time each played, and by no segment that counts. It counts once its segment is verified and saved |
| Gray | Never run |
| Purple | Parity |
| Red | No parity (failed with the comparison core's current build) |
| Orange (on the map) | Failed with an older build of the comparison core |
| Blue | Unreachable code or data (coverage.toml) |
| Default text color | Uncovered |
| Gray ring | A segment that needs play |
| Coral, with a **!** | A segment whose ending changed |
| Italic yellow title | An unsaved segment (edited here, or an agent's draft) |
