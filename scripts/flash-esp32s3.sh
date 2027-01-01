#!/usr/bin/env bash
# Usage: flash-esp32s3.sh [firmware.bin] [port]
# Writes a Ghost program to an ESP32-S3 over USB, replacing what it boots now.
# The boot ROM starts Ghost directly, so the image goes to address 0, where an
# ESP-IDF or Arduino bootloader would otherwise be. The part of the flash that
# gets overwritten is saved first, next to the firmware file.
set -euo pipefail

BIN="${1:-build/teach.bin}"
PORT="${2:-/dev/ttyACM0}"
if [[ ! -f $BIN ]]; then
  echo "No firmware at $BIN. Build it first:" >&2
  echo "  ghc build examples/teach.ghost --target esp32s3 -o build" >&2
  exit 1
fi
tool=$(command -v esptool || command -v esptool.py) || {
  echo "esptool is missing. Install it with: pip install esptool" >&2
  exit 1
}
# Flash is erased in 4 KB sectors.
size=$(( ($(wc -c < "$BIN") + 4095) / 4096 * 4096 ))
backup="$(dirname "$BIN")/esp32s3-backup-$(date +%Y%m%d-%H%M%S).bin"
"$tool" --chip esp32s3 --port "$PORT" --baud 460800 read_flash 0x0 "$size" "$backup"
if [[ ! -f $backup || $(wc -c < "$backup") -ne $size ]]; then
  echo "Backup incomplete; board not changed." >&2
  exit 1
fi
echo "Previous contents saved. To restore them:"
echo "  $tool --chip esp32s3 --port $PORT write_flash 0x0 $backup"
"$tool" --chip esp32s3 --port "$PORT" --baud 460800 write_flash 0x0 "$BIN"
echo "Done. Read the output with: screen $PORT 115200"
