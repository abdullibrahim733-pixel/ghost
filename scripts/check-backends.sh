#!/usr/bin/env bash
# Run from the checkout. No connected board or flashing tools required.
# Independent checks run at the same time; output follows in a fixed order. A check
# that lacks its tools returns 77 and is listed as skipped.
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

driver_registers() {
    [[ $(uname -s) == Linux ]] || { echo "Skipping register tests (Linux only)"; return 77; }
    for board in BOARD_BLACKPILL BOARD_NUCLEO; do
        cc -std=gnu11 -O2 "${warn[@]}" -D"$board" tests/stm32_teach.c runtime/learn/ghost_learn.c -lm -o "$work/teach-sim"
        "$work/teach-sim"
    done
    cc -std=gnu11 -O1 -w tests/stm32_hal.c "${learn[@]}" -o "$work/hal"
    "$work/hal"
    cc -std=gnu11 -O1 -w tests/esp32s3_hal.c "${learn[@]}" -o "$work/hal-s3"
    "$work/hal-s3"
}

flash_script() { bash tests/flash_esp32s3.sh; }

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
    command -v arm-none-eabi-gcc >/dev/null || { echo "Skipping STM32 link checks (arm-none-eabi-gcc missing)"; return 77; }
    mkdir "$work/stm32"
    for src in examples/{blink,blink_hal,hello,edge_ai,learner,brain_selftest,teach}.ghost tests/elif.ghost; do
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
    "$compiler" c tests/print_types.ghost | sed 's/void main()/void ghost_main()/' > "$work/print.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/print.c" tests/host_board.c "${learn[@]}" -o "$work/print-c"
    "$compiler" llvm tests/print_types.ghost | sed 's/@main(/@ghost_main(/' > "$work/print.ll"
    clang -Wno-override-module "$work/print.ll" tests/host_board.c "${learn[@]}" -o "$work/print-llvm"
    printf -- '-5 200 -300 60000 -7 4000000000 -5000000000 -0.500000\r\n-4\r\n' > "$work/print.txt"
    "$work/print-c" | cmp - "$work/print.txt"
    "$work/print-llvm" | cmp - "$work/print.txt"
    "$compiler" c tests/print_tensor.ghost | sed 's/void main()/void ghost_main()/' > "$work/tensor.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/tensor.c" tests/host_board.c "${learn[@]}" -o "$work/tensor-c"
    "$compiler" llvm tests/print_tensor.ghost | sed 's/@main(/@ghost_main(/' > "$work/tensor.ll"
    clang -Wno-override-module "$work/tensor.ll" tests/host_board.c "${learn[@]}" -o "$work/tensor-llvm"
    values='Tensor[3]: [0.500000, 0.500000, 0.500000]'
    printf -- "t = $values end 7\r\n$values\r\n" > "$work/tensor.txt"
    "$work/tensor-c" | cmp - "$work/tensor.txt"
    "$work/tensor-llvm" | cmp - "$work/tensor.txt"
    "$compiler" c tests/scopes.ghost | sed 's/void main()/void ghost_main()/' > "$work/scopes.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/scopes.c" tests/host_board.c "${learn[@]}" -o "$work/scopes-c"
    "$compiler" llvm tests/scopes.ghost | sed 's/@main(/@ghost_main(/' > "$work/scopes.ll"
    clang -Wno-override-module "$work/scopes.ll" tests/host_board.c "${learn[@]}" -o "$work/scopes-llvm"
    printf 'number 5\r\ntext\r\n9\r\nTensor[3]: [0.000000, 0.000000, 0.000000]\r\n42\r\n7\r\n' > "$work/scopes.txt"
    "$work/scopes-c" | cmp - "$work/scopes.txt"
    "$work/scopes-llvm" | cmp - "$work/scopes.txt"
    "$compiler" run tests/scopes.ghost > "$work/scopes-vm.txt"
    # The VM formats tensors differently.
    head -6 "$work/scopes-vm.txt" | grep -v Tensor | cmp - <(grep -v Tensor "$work/scopes.txt" | tr -d '\r')
    "$compiler" c tests/elif.ghost | sed 's/void main()/void ghost_main()/' > "$work/elif.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/elif.c" tests/host_board.c "${learn[@]}" -o "$work/elif-c"
    "$compiler" llvm tests/elif.ghost | sed 's/@main(/@ghost_main(/' > "$work/elif.ll"
    clang -Wno-override-module "$work/elif.ll" tests/host_board.c "${learn[@]}" -o "$work/elif-llvm"
    printf '%s\r\n' if low 'first elif' middle 'second elif' 'else 3' 'end 3' > "$work/elif.txt"
    "$work/elif-c" | cmp - "$work/elif.txt"
    "$work/elif-llvm" | cmp - "$work/elif.txt"
    "$compiler" run tests/elif.ghost > "$work/elif-vm.txt"
    head -7 "$work/elif-vm.txt" | cmp - <(tr -d '\r' < "$work/elif.txt")
    "$compiler" c tests/globals.ghost | sed 's/void main()/void ghost_main()/' > "$work/globals.c"
    cc -std=gnu11 -I runtime/esp32s3 "$work/globals.c" tests/host_board.c "${learn[@]}" -o "$work/globals-c"
    "$compiler" llvm tests/globals.ghost | sed 's/@main(/@ghost_main(/' > "$work/globals.ll"
    clang -Wno-override-module "$work/globals.ll" tests/host_board.c "${learn[@]}" -o "$work/globals-llvm"
    printf '%s\r\n' 'inner 5' 'global 100' 'param 7' 'global 101' 'local 9' > "$work/globals.txt"
    "$work/globals-c" | cmp - "$work/globals.txt"
    "$work/globals-llvm" | cmp - "$work/globals.txt"
    "$compiler" run tests/globals.ghost > "$work/globals-vm.txt"
    head -5 "$work/globals-vm.txt" | cmp - <(tr -d '\r' < "$work/globals.txt")
    "$compiler" run tests/print_types.ghost > "$work/print-vm.txt"
    head -2 "$work/print-vm.txt" | cmp - <(tr -d '\r' < "$work/print.txt")
    echo "C backend, LLVM backend and VM agree"
}

have_emulator() {
    command -v qemu-system-xtensa >/dev/null ||
        [[ -x ${GHOST_SIM:-$HOME/esp/ghost-sim}/qemu/qemu/bin/qemu-system-xtensa ]]
}
esp32s3_learning() {
    have_emulator || { echo "Skipping ESP32-S3 emulation (Espressif QEMU missing)"; return 77; }
    ./scripts/simulate-esp32s3.sh examples/brain_selftest.ghost 40
}
esp32s3_runtime() {
    have_emulator || { echo "Skipping ESP32-S3 emulation (Espressif QEMU missing)"; return 77; }
    ./scripts/simulate-esp32s3.sh tests/board_check.ghost 40
}

checks=(learning_library flash_script driver_registers example_syntax stm32_builds backends_agree
    esp32s3_learning esp32s3_runtime)
pids=()
for check in "${checks[@]}"; do
    (set -e; "$check") > "$work/$check.log" 2>&1 &
    pids+=($!)
done
failed=0
for i in "${!checks[@]}"; do
    status=ok
    code=0
    wait "${pids[$i]}" || code=$?
    case $code in
        0) ;;
        77) status=skipped ;;
        *) status=FAILED; failed=1 ;;
    esac
    echo "=== ${checks[$i]}: $status"
    cat "$work/${checks[$i]}.log"
done
exit "$failed"
