#!/usr/bin/env bash
# Builds the GBA test ROM and its ELF (the symbol map) into examples/gba-test/build/.
# Needs LLVM's clang and llvm-objcopy (Homebrew's llvm, or any LLVM with the ARM target)
# and an ELF linker for ARM: ld.lld, or the rust-lld that comes with Rust.
#
# Usage: build-rom.sh [--compile]
#   The C part is assembled from src/main.s, the compiler's output for src/main.c, so every
#   LLVM version builds the same ROM (the one config.toml pins): what a compiler makes of
#   main.c differs from one version to the next.
#   --compile   compile src/main.c with this machine's clang and write src/main.s again:
#               after changing main.c. The ROM may then differ (README.md).
set -euo pipefail

compile=""
case "${1:-}" in
  --compile) compile=1 ;;
  "") ;;
  *) echo "unknown option $1"; exit 1 ;;
esac

here="$(cd "$(dirname "$0")" && pwd)"
build="$here/build"
mkdir -p "$build"

find_tool() {
  for t in "$@"; do
    if command -v "$t" >/dev/null 2>&1; then command -v "$t"; return; fi
  done
  return 1
}
llvm_bin="$(brew --prefix llvm 2>/dev/null || true)/bin"
clang="$(find_tool "$llvm_bin/clang" clang)" || { echo "needs clang"; exit 1; }
objcopy="$(find_tool "$llvm_bin/llvm-objcopy" llvm-objcopy)" || { echo "needs llvm-objcopy"; exit 1; }
if lld="$(find_tool "$llvm_bin/ld.lld" ld.lld)"; then
  link=("$lld" -m armelf)
else
  # rust-lld ships with Rust: in the active toolchain, or any rustup toolchain.
  rust_lld=""
  for c in "$(rustc --print sysroot 2>/dev/null)"/lib/rustlib/*/bin/rust-lld "$HOME"/.rustup/toolchains/*/lib/rustlib/*/bin/rust-lld; do
    if [ -x "$c" ]; then rust_lld="$c"; break; fi
  done
  [ -n "$rust_lld" ] || { echo "needs ld.lld or rust-lld"; exit 1; }
  link=("$rust_lld" -flavor gnu -m armelf)
fi

# Paths in the debug information are from this folder, not from where it is on this machine.
asm_flags=(--target=armv4t-none-eabi -mcpu=arm7tdmi -g "-fdebug-prefix-map=$here=.")
flags=("${asm_flags[@]}" -ffreestanding -fno-builtin -nostdlib -O2)
"$clang" "${asm_flags[@]}" -c "$here/src/crt0.s" -o "$build/crt0.o"
"$clang" "${asm_flags[@]}" -c "$here/src/iwram.s" -o "$build/iwram.o"
"$clang" "${asm_flags[@]}" -c "$here/src/veneers.s" -o "$build/veneers.o"
if [ -n "$compile" ]; then
  # The same code twice: main.s without debug information, which is what is kept, and
  # main.o with it, for the ELF.
  {
    echo "@ Generated from main.c by \`build-rom.sh --compile\` ($("$clang" --version | sed -n 's/.*version \([0-9.]*\).*/clang \1/p;q')): not edited by hand."
    echo "@ build-rom.sh assembles this file, so the ROM doesn't depend on the compiler."
    "$clang" "${flags[@]}" -mthumb -g0 -S "$here/src/main.c" -o - | grep -v '^[[:space:]]*\.ident'
  } > "$here/src/main.s"
  "$clang" "${flags[@]}" -mthumb -c "$here/src/main.c" -o "$build/main.o"
else
  "$clang" "${asm_flags[@]}" -c "$here/src/main.s" -o "$build/main.o"
fi
"${link[@]}" -T "$here/src/gba.ld" "$build/crt0.o" "$build/main.o" "$build/veneers.o" "$build/iwram.o" -o "$build/gba-test.elf"
"$objcopy" -O binary "$build/gba-test.elf" "$build/gba-test.gba"
echo "built $build/gba-test.gba"
