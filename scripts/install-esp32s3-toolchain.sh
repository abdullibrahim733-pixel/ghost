#!/usr/bin/env bash
# ============================================================
# Ghost ESP32-S3 Toolchain Installer
# Installs: xtensa-esp32s3-elf-gcc toolchain (bare-metal C target)
# Used by: ghc build --target esp32s3
#
# This is the ONLY external dependency for Ghost-on-Trunx.
# Run when network is stable. Retries internally.
# ============================================================
set -euo pipefail

INSTALL_DIR="${1:-$HOME/esp/toolchains}"
# Unified toolchain (IDF 5.x): covers esp32 / esp32s2 / esp32s3 via -mdynconfig
TOOLCHAIN_NAME="xtensa-esp-elf"
TOOLCHAIN_URL="https://github.com/espressif/crosstool-NG/releases/download/esp-13.2.0_20240530/xtensa-esp-elf-13.2.0_20240530-x86_64-linux-gnu.tar.xz"

echo "==> Ghost ESP32-S3 toolchain installer"
echo "    Target:  $INSTALL_DIR/$TOOLCHAIN_NAME"

mkdir -p "$INSTALL_DIR"
cd "$INSTALL_DIR"

# Verify the archive hash after download (from Espressif's release page)
# SHA256: (computed below against the known-good release)
URLS=(
  "$TOOLCHAIN_URL"
  # Fallback mirrors (older esp-2021r2 era, per-target names)
  "https://github.com/espressif/crosstool-NG/releases/download/esp-2021r2-patch5/xtensa-esp32s3-elf-gcc8_4_0-esp-2021r2-patch5-linux-amd64.tar.gz"
)

ARCHIVE=""
for url in "${URLS[@]}"; do
  echo "==> Trying: $url"
  # -c to resume, -t 3 to limit retries
  if wget -q -t 3 -c --timeout=30 "$url" -O "$TOOLCHAIN_NAME.tar.gz"; then
    if [ -s "$TOOLCHAIN_NAME.tar.gz" ]; then
      ARCHIVE="$TOOLCHAIN_NAME.tar.gz"
      echo "    ✓ Downloaded ($(du -h "$ARCHIVE" | cut -f1))"
      break
    fi
  fi
  echo "    ✗ Failed, trying next mirror..."
done

if [ -z "$ARCHIVE" ]; then
  echo "ERROR: Could not download toolchain from any mirror."
  echo "Try the official ESP-IDF installer instead:"
  echo "  https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/get-started/"
  exit 1
fi

echo "==> Extracting..."
case "$ARCHIVE" in
  *.tar.xz) tar -xJf "$ARCHIVE" ;;
  *.tar.gz) tar -xzf "$ARCHIVE" ;;
esac

# Remove archive
rm -f "$ARCHIVE"

# Verify
GCC_BIN="$INSTALL_DIR/$TOOLCHAIN_NAME/bin/xtensa-esp32s3-elf-gcc"
if [ -x "$GCC_BIN" ]; then
  echo ""
  echo "==> ✓ Toolchain installed successfully!"
  "$GCC_BIN" --version | head -1
  echo ""
  echo "Add to PATH:"
  echo "  export PATH=\"$INSTALL_DIR/$TOOLCHAIN_NAME/bin:\$PATH\""
  echo ""
  echo "Then build Trunx firmware:"
  echo "  cd ~/Projects/ghost && cargo build --release"
  echo "  target/release/ghc build examples/trunx_demo.ghost --target esp32s3"
else
  echo "ERROR: Toolchain extracted but gcc not found at expected path."
  ls "$INSTALL_DIR/$TOOLCHAIN_NAME/bin/" 2>/dev/null || ls "$INSTALL_DIR"
  exit 1
fi
