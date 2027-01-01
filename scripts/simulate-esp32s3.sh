#!/usr/bin/env bash
# Usage: simulate-esp32s3.sh [program.ghost] [seconds]
# Builds a Ghost program for ESP32-S3 and boots it in Espressif's QEMU through
# the real boot ROM. Ends at "GHOST TEST PASS" or "GHOST TEST FAIL", or when
# time runs out. A crash also ends it. QEMU does not model the ADC, sensors or buttons.
# Tools are looked up in PATH and in GHOST_SIM (default ~/esp/ghost-sim).
set -euo pipefail
cd "$(dirname "$0")/.."
src=${1:-examples/brain_selftest.ghost}
seconds=${2:-30}
sim=${GHOST_SIM:-$HOME/esp/ghost-sim}
export PATH="$PATH:$sim/gcc/xtensa-esp-elf/bin:$sim/venv/bin:$sim/qemu/qemu/bin"
if [[ -e $sim/shim/libslirp.so.0 ]] && ! ldconfig -p | grep -q 'libslirp\.so\.0'; then
    export LD_LIBRARY_PATH="$sim/shim${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
work=$(mktemp -d)
qemu=
trap '[[ -z $qemu ]] || kill "$qemu" 2>/dev/null || true; rm -rf "$work"' EXIT
cargo build --locked --quiet
"${CARGO_TARGET_DIR:-target}/debug/ghc" build "$src" --target esp32s3 -o "$work"
# A 4 MB flash chip with the program where the boot ROM looks for it.
truncate -s 4M "$work/flash.img"
dd if="$work/$(basename "$src" .ghost).bin" of="$work/flash.img" conv=notrunc status=none
qemu-system-xtensa -M esp32s3 -display none -monitor none -nic none \
    -drive "file=$work/flash.img,if=mtd,format=raw" \
    -serial "file:$work/serial.log" 2>"$work/qemu.log" &
qemu=$!
for ((i = 0; i < seconds * 10; i++)); do
    if grep -qE 'GHOST TEST|Guru Meditation' "$work/serial.log" 2>/dev/null; then break; fi
    kill -0 "$qemu" 2>/dev/null || break
    sleep 0.1
done
tr -d '\r' < "$work/serial.log"
cat "$work/qemu.log" >&2
grep -q 'GHOST TEST PASS' "$work/serial.log" || { echo "No pass reported within $seconds s" >&2; exit 1; }
