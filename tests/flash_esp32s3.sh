#!/usr/bin/env bash
# Checks that flash-esp32s3.sh never writes without a complete backup.
# Uses a fake esptool, so no board is touched.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin"
cat > "$work/bin/esptool" <<'E'
#!/usr/bin/env bash
echo "$*" >> "$LOG"
if [[ $* == *read_flash* ]]; then
    [[ $MODE != fail ]] || exit 1
    size=${*: -2:1}
    [[ $MODE != short ]] || size=10
    head -c "$size" /dev/zero > "${@: -1}"
fi
E
chmod +x "$work/bin/esptool"
export PATH="$work/bin:$PATH" LOG="$work/log" MODE
head -c 5000 /dev/zero > "$work/app.bin"
for MODE in fail short; do
    : > "$LOG"
    if ./scripts/flash-esp32s3.sh "$work/app.bin" port >/dev/null 2>&1; then
        echo "flashed although the backup was: $MODE" >&2; exit 1
    fi
    if grep -q write_flash "$LOG"; then echo "wrote after backup: $MODE" >&2; exit 1; fi
done
MODE=ok; : > "$LOG"
./scripts/flash-esp32s3.sh "$work/app.bin" port >/dev/null
[[ $(wc -l < "$LOG") -eq 2 ]]
sed -n 1p "$LOG" | grep -q 'read_flash 0x0 8192 '
sed -n 2p "$LOG" | grep -q "write_flash 0x0 $work/app.bin"
echo "ESP32-S3 flash script backs up before writing"
