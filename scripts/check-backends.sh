#!/usr/bin/env bash
# Run from the checkout. No connected board or flashing tools required.
# Independent checks run at the same time; each prints its output when done.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build --locked
compiler="${CARGO_TARGET_DIR:-target}/debug/ghc"
warn=(-Wall -Wextra -Werror)
learn=(runtime/learn/ghost_learn.c runtime/learn/ghost_brain.c)

learning_library() {
    cc -std=c11 "${warn[@]}" tests/plasticity.c -o "$work/plasticity"
    "$work/plasticity"
    cc -std=c11 -O2 "${warn[@]}" tests/learn.c runtime/learn/ghost_learn.c -lm -o "$work/learn"
    "$work/learn"
    for src in "${learn[@]}"; do
        clang --target=riscv32 -march=rv32imc -mabi=ilp32 -ffreestanding -Os "${warn[@]}" \
            -c "$src" -o "$work/learn-rv32.o"
    done
}

stm32_registers() {
    [[ $(uname -s) == Linux ]] || { echo "Skipping STM32 register tests (Linux only)"; return 0; }
    for board in BOARD_BLACKPILL BOARD_NUCLEO; do
        cc -std=gnu11 -O2 "${warn[@]}" -D"$board" tests/stm32_teach.c runtime/learn/ghost_learn.c -lm -o "$work/teach-sim"
        "$work/teach-sim"
    done
    cc -std=gnu11 -O1 -w tests/stm32_hal.c "${learn[@]}" -o "$work/hal"
    "$work/hal"
}

example_syntax() {
    for src in examples/*.ghost; do
        echo "Checking $src"
        "$compiler" llvm "$src" | llvm-as -o /dev/null
        "$compiler" c "$src" | cc -std=c11 -ffreestanding -Werror -I runtime/esp32s3 -x c -fsyntax-only -
    done
    "$compiler" c examples/edge_ai.ghost | cc -std=c11 -ffreestanding -Werror -I runtime/esp32 -x c -fsyntax-only -
    "$compiler" llvm examples/edge_ai.ghost --target esp32c3 | llc -filetype=obj -o "$work/edge-rv32.o"
}

stm32_builds() {
    command -v arm-none-eabi-gcc >/dev/null || { echo "Skipping STM32 link checks (arm-none-eabi-gcc missing)"; return 0; }
    mkdir "$work/stm32"
    for src in examples/{blink,blink_hal,hello,edge_ai,learner,brain_selftest,teach}.ghost; do
        "$compiler" build "$src" --target stm32f411 -o "$work/stm32"
        test -s "$work/stm32/$(basename "$src" .ghost).bin"
    done
    ./scripts/build-stm32-teach.sh "$work" blackpill
    ./scripts/build-stm32-teach.sh "$work" nucleo
}

# The same Ghost programs through both backends, run on the build host.
backends_agree() {
    "$compiler" c tests/learning.ghost > "$work/train.c"
    cc -std=c11 -I runtime/esp32s3 "$work/train.c" tests/learning.c -o "$work/train-c"
    "$work/train-c"
    "$compiler" llvm tests/learning.ghost > "$work/train.ll"
    clang -Wno-override-module "$work/train.ll" tests/learning.c -o "$work/train-llvm"
    "$work/train-llvm"
    "$compiler" c examples/brain_selftest.ghost | sed 's/void main()/void ghost_main()/' > "$work/brain.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/brain.c" tests/host_board.c "${learn[@]}" -o "$work/brain-c"
    "$compiler" llvm examples/brain_selftest.ghost | sed 's/@main(/@ghost_main(/' > "$work/brain.ll"
    clang -Wno-override-module "$work/brain.ll" tests/host_board.c "${learn[@]}" -o "$work/brain-llvm"
    "$work/brain-c" | tee "$work/brain-c.txt"
    "$work/brain-llvm" > "$work/brain-llvm.txt"
    cmp "$work/brain-c.txt" "$work/brain-llvm.txt"
    grep -q 'GHOST TEST PASS' "$work/brain-c.txt"
    echo "C and LLVM backends agree"
}

have_emulator() {
    command -v qemu-system-xtensa >/dev/null ||
        [[ -x ${GHOST_SIM:-$HOME/esp/ghost-sim}/qemu/qemu/bin/qemu-system-xtensa ]]
}
esp32s3_learning() {
    have_emulator || { echo "Skipping ESP32-S3 emulation (Espressif QEMU missing)"; return 0; }
    ./scripts/simulate-esp32s3.sh examples/brain_selftest.ghost 40
}
esp32s3_runtime() {
    have_emulator || return 0
    ./scripts/simulate-esp32s3.sh tests/board_check.ghost 40
}

checks=(learning_library stm32_registers example_syntax stm32_builds backends_agree
    esp32s3_learning esp32s3_runtime)
pids=()
for check in "${checks[@]}"; do
    (set -e; "$check") > "$work/$check.log" 2>&1 &
    pids+=($!)
done
failed=0
for i in "${!checks[@]}"; do
    status=ok
    wait "${pids[$i]}" || { status=FAILED; failed=1; }
    echo "=== ${checks[$i]}: $status"
    cat "$work/${checks[$i]}.log"
done
exit "$failed"
