# Contributing to Ghost

Start with a small Ghost program that demonstrates the change. For a bug, include the command, expected output, actual output, Git revision, host OS and relevant tool versions. For hardware reports, include the board revision and distinguish a successful build from a test on a device.

## Local checks

Use a current stable Rust toolchain with rustfmt. Run these commands from the repository root.

```sh
cargo fmt --all -- --check
cargo test --locked
./scripts/check-backends.sh
```

Backend checks use `cc`, `clang`, `llvm-as` and `llc`. ARM checks also need `llvm-mc`, `llvm-objcopy` and `arm-none-eabi-gcc`. The script skips the ARM link stage if that cross compiler is absent. No check flashes hardware.

## Pull requests

- Keep a change focused and add a regression test under `tests/`.
- When changing learning rules, compare the VM and both backends using `tests/learning.ghost`. Update the expected values in the Rust and C tests together.
- If you change the C emitter or sensor demo, regenerate the checked-in example with `cargo run -- c examples/edge_ai.ghost > examples/edge_ai.c`.
- Describe what you tested and which boards or toolchains were unavailable. Leave generated build directories and private device configuration out of commits.
