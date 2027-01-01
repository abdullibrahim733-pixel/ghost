#!/usr/bin/env bash
# Usage: build-stm32-teach.sh [output-dir] [blackpill|nucleo]
# Builds teach.elf and teach.bin. Does not flash a board.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-build}
case ${2:-blackpill} in
    blackpill) board=BOARD_BLACKPILL ;;
    nucleo) board=BOARD_NUCLEO ;;
    *) echo "Unknown board: $2 (use blackpill or nucleo)" >&2; exit 2 ;;
esac
mkdir -p "$out"
arm-none-eabi-gcc -mcpu=cortex-m4 -mthumb -mfloat-abi=soft -std=c11 -Os -D"$board" \
    -ffreestanding -fno-tree-loop-distribute-patterns -ffunction-sections \
    -nostdlib -Wl,--gc-sections -T runtime/stm32f411/link.ld \
    runtime/stm32f411/startup.s runtime/stm32f411/ghost_rt.c \
    runtime/learn/ghost_learn.c examples/stm32_teach/main.c \
    -lgcc -o "$out/teach.elf"
arm-none-eabi-objcopy -O binary "$out/teach.elf" "$out/teach.bin"
arm-none-eabi-size "$out/teach.elf"
