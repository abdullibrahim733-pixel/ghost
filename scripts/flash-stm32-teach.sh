#!/usr/bin/env bash
# Usage: flash-stm32-teach.sh blackpill|nucleo
# Saves the board's current flash, then writes the teaching example.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# -eq 1 ]] || { echo "Usage: $0 blackpill|nucleo" >&2; exit 2; }
probe=$(st-info --connect-under-reset --probe 2>&1 || true)
if ! grep -qi 'chipid:.*0x0*431' <<<"$probe"; then
    echo "$probe" >&2
    echo "No STM32F411 found through ST-Link. Check USB, SWDIO, SWCLK, GND, 3V3 and NRST." >&2
    exit 1
fi
./scripts/build-stm32-teach.sh build "$1"
backup=build/flash-backup-$(date +%Y%m%d-%H%M%S).bin
st-flash --connect-under-reset read "$backup" 0x08000000 0x80000
[[ $(stat -c %s "$backup") -eq 524288 ]] || { echo "Backup incomplete; board not changed." >&2; exit 1; }
echo "Previous firmware saved to $backup"
st-flash --connect-under-reset --reset write build/teach.bin 0x08000000
echo "Flashed. The LED should flicker for 2 seconds, then hold its first answer."
