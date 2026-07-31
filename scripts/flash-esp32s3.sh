#!/usr/bin/env bash
# ============================================================
# Ghost ESP32-S3 Flash Script
# Flashes a compiled Ghost .bin to an ESP32-S3 via USB-C
# ============================================================
set -euo pipefail

BIN="${1:-build/trunx_demo.bin}"
PORT="${2:-/dev/ttyACM0}"

if [ ! -f "$BIN" ]; then
  echo "ERROR: Binary not found: $BIN"
  echo "Build it first:"
  echo "  ghc build examples/trunx_demo.ghost --target esp32s3"
  exit 1
fi

# ESP32-S3 flash layout
# 0x0       - bootloader
# 0x8000    - partition table
# 0x10000   - application (Ghost firmware)
APP_OFFSET=0x10000

echo "==> Flashing $BIN to ESP32-S3 on $PORT"
echo "    Offset: $APP_OFFSET"

# esptool handles bootloader/partition table if present; Ghost firmware
# is bare-metal (no IDF bootloader), so we flash just the app image.
# If you later move to ESP-IDF, add:
#   --before default_reset --after hard_reset
#   write_flash 0x0 bootloader.bin 0x8000 partitions.bin $APP_OFFSET "$BIN"
esptool.py --chip esp32s3 --port "$PORT" --baud 921600 \
  write_flash --flash_mode dio --flash_size 16MB --flash_freq 80m \
  $APP_OFFSET "$BIN"

echo ""
echo "==> ✓ Flash complete! Monitor serial with:"
echo "    screen $PORT 115200"
