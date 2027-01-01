#!/usr/bin/env bash
# Usage: flash-esp32s3.sh [firmware.bin] [port]
# Writes a Ghost program to an ESP32-S3 over USB, replacing what it boots now.
# The boot ROM starts Ghost directly, so the image goes to address 0, where an
# ESP-IDF or Arduino bootloader would otherwise be.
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
"$tool" --chip esp32s3 --port "$PORT" --baud 460800 write_flash 0x0 "$BIN"
echo "Done. Read the output with: screen $PORT 115200"
