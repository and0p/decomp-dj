# GBA test ROM

A tiny Game Boy Advance program, built from source here, for trying the mGBA connector and
the ARM decoder end to end. It draws nothing (the screen is one colour that changes); each
button runs different code:

| Code | Where | Runs on |
| --- | --- | --- |
| `_start` (start-up, with the cartridge header as data) | ROM, ARM | power-on |
| `main` | ROM, Thumb | every frame |
| `on_a`, with a jump table in the middle of the code | ROM, Thumb | A |
| `on_b`, with conditional instructions | ROM, ARM, reached through a veneer (`src/veneers.s`) | B |
| `on_start` | ROM, Thumb | Start (no segment presses it: it stays uncovered) |
| `on_direction` | ROM, Thumb | Left, Right |
| `iwram_mix` | IWRAM, ARM, copied there at start-up | Left, Right |

## Building

```sh
./build-rom.sh                  # build/gba-test.gba and build/gba-test.elf
../../connectors/mgba/build.sh  # the core, into build/cores/ at the repository root
```

`build-rom.sh` needs LLVM's `clang` and `llvm-objcopy` (Homebrew's `llvm`) and an ELF linker
for ARM: `ld.lld`, or the `rust-lld` that comes with Rust. No GBA toolchain is needed.

Then set the ROM in `.local/local.toml` (relative to this folder):

```toml
[rom]
path = "build/gba-test.gba"
```

The core needs no setting: `config.toml` names it (`mgba_libretro`), and dj finds it in
`build/cores/`.

and play it: `dj -C examples/gba-test check`, `dj -C examples/gba-test summary`.

## The project

- **Segments:** boot and idle for 60 frames, then hold A, tap B twice, press Right.
- **Hashes:** IWRAM and EWRAM through the memory maps, and SRAM (see
  [connectors/mgba](../../connectors/mgba/README.md#for-a-project)).
- **Symbols:** `symbols/gba-test.elf`, with `rom_header = 0x08000000`.
- **Coverage:** 113 of 140 instructions (80.7%). Not covered: `on_start` (Start isn't
  pressed), the `b` after `bx pc` in each veneer (never runs), the loop after
  `main` returns (never does), and `iwram_mix`, which runs from IWRAM: coverage rolls up only
  ROM, so it shows as never entered.

The ROM isn't committed (`config.toml` pins its sha256); the ELF is, as `symbols/gba-test.elf`.

- **Every LLVM version builds the same ROM** (checked with LLVM 14 on Ubuntu 22.04 and LLVM
  23 on macOS). What a compiler makes of `src/main.c` differs from one version to the next,
  so `build-rom.sh` doesn't compile it: it assembles `src/main.s`, the compiler's output,
  which is committed. The calls from Thumb to ARM code go through `src/veneers.s` and not
  through thunks the linker writes, which differ between linkers too.
- **After changing `main.c`,** run `./build-rom.sh --compile`. It compiles the C with your
  clang and writes `main.s` again. The ROM is then another one: copy `build/gba-test.elf`
  into `symbols/`, update `[rom] sha256`, and re-record with `dj verify --accept`.
- **The ELF `build-rom.sh` makes without `--compile`** has no line numbers for `main.c`.
  The one in `symbols/` has them.
