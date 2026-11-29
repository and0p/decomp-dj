<div align="center">
  <img src="logo.png" alt="the decomp-dj logo, which is a stylized pixel-art turntable with the two discs and some buttons resembling the coverage and parity graphs">

# decomp-dj

### Streamlined dynamic analysis and playtesting for retro game decomps and ports
</div>

* Create and edit git-friendly, branching, TAS-style input replays to reach any game state.
* Automate regression testing on decomps by running them side-by-side with the original game, interactively or headless for CI/CD.
* Track and visualize coverage and parity at function and block levels.
* Cache savestates on developer machines to quickly navigate the game in real-time.
* Cross-reference replay frames to executed code blocks for quick traces of complex functions and rare logic branches.
* Avoid committing large blobs of (potentially copyright-violating) reference savestates to your repo.
* Connect your AI agent to the MCP, allowing it to:
  * Jump, step, and trace through metadata-rich gameplay segments.
  * Fuzz and test game logic.
  * Learn to play the game or even create whole new input replays on your behalf.
  * Catch exactly when and why a port loses parity with the original game.
  * Decomp with more accurate comments and symbol names.

## What this project is for

Decompiling and porting a retro game is an arduous task, even with AI assistance:
* Byte-exact decomps are costly and time-consuming, but non-matching decomps require extensive bug testing.
* Porting is required to avoid emulating original syscalls on modern hardware, introducing innaccuracies when not accounting for original hardware and timing quirks.
* Accurate symbol names and comments require hands-on dynamic analysis.

These issues require developers to emulate the games and play them into specific states for dynamic analysis and comparison, leaving a messy trail of save states on their local machines. These save states often contain copyrighted data, so they cannot be committed to an open-source repo for collaborators. AI agents will often reference these files in clean-room analysis and documentation, leading to confusing mentions of files called `about_to_land_power_atk_on_abb_lvl_6_again.sav` that don't live in the repo.

`decomp-dj` solves these issues by assuming that the baseline -- a ROM and emulator pinned by hash/version -- is input-deterministic (or can reasonably be made so) and therefore all states in the game can be reached within a branching series of input sequences. These sparse, text-based input sequences can be committed to the repo, allowing any collaborators to view and edit them. Playing these sequences back creates a cache of efficiently paged memory snapshots on the local machine, allowing for rapid navigation between game states for dynamic analysis and tracing.

## Supported Systems

These are libretro cores patched with extension functions that let us hook into execution, read more memory, and decode. The patches are stored in [connectors/](./connectors/).

* NES
* SNES
* Gameboy / Gameboy Color
* Gameboy Advanced
* N64
* Sega Genesis / Mega Drive, Sega/Mega CD, Master System, Game Gear & SG-1000

More coming soon!

## Quick Start
*This documentation is WIP as the app is still in alpha.*

### Project Setup
1. Download the latest [release](https://github.com/and0p/decomp-dj/releases/) for your OS and extract it
2. Run `dj-gui`
3. Create **New Project**
   1. Select the ROM for the game you're porting
   2. Select a folder for the project. I'd recommend `dj/` in the root of your port repo.
   3. The libretro emulator core should be selected by default based on the ROM. You can also specify your own.
   4. (Optional) Select a symbol file. This will name game functions and build the coverage graph more accurately.

### Creating input segments and getting coverage
- Add inputs in the piano roll or by playing the game in real time (inputs can be mapped under the File menu).
- Split and branch segments to reach different game states by right clicking on segments or under the Edit menu. Note that child segments will be marked "dirty" when their parent segments are modified in any way. Replaying all of the downstream child segments (Project -> Clean all segments) will "clean" them, though that doesn't guarantee that they have ended the same way or produced meaningful gameplay.
- Track coverage in the coverage tab. The symbol file can be updated during decomp and annotation, giving names to functions that may hint at how to reach them in the game. `[[unreachable]]` and `[[data]]` in `annotations.toml` can also mark address ranges to ignore.

### Keeping emulator playback deterministic
Some emulator/game combos will not be deterministic:
- A segment of the game played through from system boot ends one way, but playing the segment from its starting savestate produces a different result.
- Playing a segment from a mid-point produces different results that from its beginning.
- Playing the same segment twice produces slightly different results.

Any non-deterministic segment will produce a warning, indicating that the hash of memory was not the same as the last time it was run unmodified.

These is no single fix for these issues. Some games may need a small patch to make RNG more deterministic. Another might need certain flags to be set in the libretro emulator core to enforce extra accuracy.

### Checking parity with a port
You can check that a port is frame-perfect by wrapping it as a libretro core and selecting it as a comparson. By default decomp-dj will expect to compare its memory on VBLANK. This will only work if your port/decomp has the same memory layout as the game and that the original game ticks at the refresh rate with no slowdowns.

Most likely you'll want to expose some custom libretro extension functions for custom parity checking and specify the tick function end address(es) in the original game to synchronize with.

*More documentation on this incoming*

## Project Schema

TODO

## Tips

- **Don't split segments unless you have two different input sequences to test.** Prefer a descriptive marker. It's free to split it later, and splitting on a marker it will keep its descriptive name for the new segment. Markers also create memory snapshots for quicker navigation (by default).
- **Use SRAM, RAM writes, or passwords when possible.** Input replays for longer games like RPGs become much more managable with saves or passwords that lead right into each part of the game from boot, rather than one continuous playthrough. Overwriting values in RAM (such as the location reference behind a door) can also help in specific situations, but your port's wrapper will need to parse it as well.
- **Use an optimal performance profile.** NES snapshots are 407x smaller than N64 snapshots, so the frame:snapshot ratio should change. When setting up a project use the suggested profile for the system, if available. You can override it in your local config if you want to trade off hard drive space for quicker navigation via more frequent snapshots.
- **Flag unreachable code and data** Some functions / branches are genuinely not used. Some older games also interleave data tables in executable code for efficient short references. These ranges can be marked as `[[unreachable]]` and `[[data]]` in `annotations.toml`.

## Missing Features & Roadmap

* Input
  * Lightgun, mouse, and some other input types
  * Recording input with an actual controller
* Support more systems out of the box.

## License

decomp-dj is free software under the [MIT License](LICENSE.txt): the command line, the GUI,
the decoder plugin SDK and the C headers in [include/](include/).

Two kinds of folder carry their own license, each with its own `LICENSE.txt`:

- Each connector's patch takes its emulator's license, as its README in
  [connectors/](connectors/) says: GPL-3.0 for Mesen, GPL-2.0 for Mupen64Plus-Next and
  MPL-2.0 for mGBA.
- The Thwaite example in [examples/thwaite/](examples/thwaite/) is GPL-3.0-or-later, as
  Thwaite is.