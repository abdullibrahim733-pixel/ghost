#!/usr/bin/env bash
# Run from the checkout. No connected board or flashing tools required.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build --locked
compiler="${CARGO_TARGET_DIR:-target}/debug/ghc"
cc -std=c11 -Wall -Wextra -Werror tests/plasticity.c -o "$work/plasticity"
"$work/plasticity"
for src in examples/*.ghost; do
    echo "Checking $src"
    "$compiler" llvm "$src" | llvm-as -o /dev/null
    "$compiler" c "$src" | cc -std=c11 -ffreestanding -Werror -I runtime/esp32s3 -x c -fsyntax-only -
done
"$compiler" c examples/edge_ai.ghost | cc -std=c11 -ffreestanding -Werror -I runtime/esp32 -x c -fsyntax-only -
"$compiler" llvm examples/edge_ai.ghost --target esp32c3 | llc -filetype=obj -o "$work/edge-rv32.o"
if command -v arm-none-eabi-gcc >/dev/null; then
    for src in examples/{blink,blink_hal,hello,edge_ai,learner}.ghost; do
        "$compiler" build "$src" --target stm32f411 -o "$work"
        test -s "$work/$(basename "$src" .ghost).bin"
    done
else
    echo "Skipping STM32 link checks (arm-none-eabi-gcc missing)"
fi
# Run the same Ghost program through both backends on the build host.
"$compiler" c tests/learning.ghost > "$work/train.c"
cc -std=c11 -I runtime/esp32s3 "$work/train.c" tests/learning.c -o "$work/train-c"
"$work/train-c"
"$compiler" llvm tests/learning.ghost > "$work/train.ll"
clang -Wno-override-module "$work/train.ll" tests/learning.c -o "$work/train-llvm"
"$work/train-llvm"
echo "C and LLVM weight checks passed"
