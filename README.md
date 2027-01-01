# Ghost

Ghost is an experimental systems language for adaptive edge AI on microcontrollers. Write a learning loop once, run it in a host VM, then compile it to LLVM IR or C. The compiler and VM are written in Rust. The board runtimes use C and assembly.

[MIT license](LICENSE) · [Language guide](docs/ghost_language_guide.md) · [Examples](examples) · [Contributing](CONTRIBUTING.md)

## Run a sensor demo

Install stable Rust with Cargo. No board or LLVM installation is needed to use the VM.

```sh
git clone https://github.com/abdullibrahim733-pixel/ghost.git
cd ghost
cargo run --locked -- run examples/edge_ai.ghost
```

The [demo](examples/edge_ai.ghost) simulates five readings. Each reading triggers a reward or penalty, followed by a weight reset for small values. Look for `Learning complete!` and `plasticity steps: 10`. The readings are simulated, so the final weights can vary.

## How the weights change

```ghost
async task main()
    let weights = tensor(3)
    reward weights by 500.0
    punish weights by 250.0
    weights.show()
    mutate_lifecycle weights by 0.5
    weights.show()
```

Run the [test version](tests/learning.ghost) with `cargo run -- run tests/learning.ghost --entry train`. The first display shows `[0.25, 0.25, 0.25]`. The second shows `[0.0, 0.01, 0.02]`.

- `tensor(n)` allocates a zeroed vector. Use a literal length from 1 to 32,768. On boards each element occupies four bytes. Leave room for the rest of the stack and runtime.
- `reward` adds `0.001 × amount` to every weight. `punish` subtracts the same quantity.
- `mutate_lifecycle` resets weights whose magnitude is strictly below the threshold. Element `i` resets to `(i % 100) / 100`.

These are simple update rules. The VM uses double precision and the embedded runtimes use single precision. Small differences can affect updates near a threshold. Quantized inference, model import and hard real-time guarantees remain future work.

## Build and inspect

```sh
cargo build --release --locked
./target/release/ghc new my_project
./target/release/ghc run my_project/src/main.ghost
./target/release/ghc ir examples/learner.ghost
./target/release/ghc llvm examples/learner.ghost --target esp32c3
./target/release/ghc c examples/edge_ai.ghost
```

Run embedded builds from a checkout that still contains the `runtime/` directory. For STM32F411, put LLVM tools (`llc`, `llvm-mc`, `llvm-objcopy`) and `arm-none-eabi-gcc` on your PATH.

```sh
./target/release/ghc build examples/edge_ai.ghost --target stm32f411
```

The default output directory is `examples/build/`. It contains the LLVM IR, object files, ELF and raw binary. Building does not flash a board.

| Target | Backend | Verified here | Still to verify |
| --- | --- | --- | --- |
| Host | Rust VM | CLI, loops, tensor updates and simulated GPIO | Real peripherals require a board |
| STM32F411 | LLVM Thumb-2 and ARM GCC | Linked ELF and raw binary | On-board timing and GPIO |
| ESP32-C3 | LLVM RISC-V | RISC-V object generation | Linking with software floating point support, boot image and hardware |
| ESP32 and ESP32-S3 | C and Espressif GCC | Generated C syntax and host-side learning logic | Xtensa toolchain, image creation and hardware |

The Xtensa path needs Espressif GCC and `esptool.py`. Several peripheral functions are stubs, and board console output is limited. Check startup code, memory layout and pin mappings for your board before using firmware. The [language guide](docs/ghost_language_guide.md) includes design sketches as well as implemented features.

## Verify a checkout

```sh
cargo test --locked
./scripts/check-backends.sh
```

The second command needs a C compiler, Clang and LLVM tools. It checks all examples, runs generated C and LLVM against the same expected weights, and builds STM32 firmware when the ARM toolchain is available. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to report a mismatch.
