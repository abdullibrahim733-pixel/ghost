# Ghost

Ghost is an experimental systems language for adaptive edge AI on microcontrollers. Write a learning loop once, run it in a host VM, then compile it to LLVM IR or C. The compiler and VM are written in Rust. The board runtimes use C and assembly.

[MIT license](LICENSE) · [Language guide](docs/ghost_language_guide.md) · [Examples](examples) · [Contributing](CONTRIBUTING.md)

## Learn on the chip

[Ghost Learn](runtime/learn/ghost_learn.h) is a small C library that learns from raw sensor samples while it runs on the microcontroller. There is no dataset, no training on a PC and no heap. It uses 1,824 bytes of state.

```c
int action = ghost_learn_act(&brain, samples); /* raw int16 window in */
ghost_learn_reward(&brain, 1.0f);              /* +1 right, -1 wrong */
```

Weights change in proportion to the reward prediction error. Eligibility traces give credit for late rewards, and inputs adapt to their own recent range. These ideas come from neuroscience, but this is a linear learner and not a brain simulation.

[tests/learn.c](tests/learn.c) checks 20 seeds on synthetic signals: idle noise, slow vibration and fast vibration. Accuracy on fresh windows passes 99% after 300 rewards. With random rewards the average stays at chance. These signals are easy to separate, so real sensors will score lower.

[The STM32F411 example](examples/stm32_teach/main.c) reads an analog pin and is taught with two buttons. `./scripts/flash-stm32-teach.sh blackpill` (or `nucleo`) builds and flashes it through an ST-Link. Its teaching loop passes a [simulated teacher test](tests/stm32_teach.c), but it has not run on a board yet. The library also compiles for RISC-V chips such as ESP32-C3. Learned weights are lost on reset.

### From Ghost code

```ghost
brain_init(64, 2)                  # 64 samples per decision, 2 possible answers
brain_sample(adc_read(1))          # call until it returns 1: the window is full
let answer = brain_act()           # 0 or 1, sometimes a guess so it can explore
brain_reward(100)                  # 100 right, -100 wrong
let best = brain_predict()         # best answer, nothing learned
```

| Function | Result |
| --- | --- |
| `brain_init(window, actions)` | Starts over. `window` is a power of two from 8 to 256, `actions` 2 to 8 |
| `brain_sample(value)` | 1 when the window is full, otherwise 0. Values from -32768 to 32767 |
| `brain_act()`, `brain_predict()` | The chosen answer, counted from 0. Both empty the window |
| `brain_reward(percent)` | 0. Accepts -100 to 100, after `brain_act()` |
| `adc_read(pin)` | 0 to 4095, or -1 if the pin has no ADC. ESP32-S3: GPIO1 to GPIO10. STM32F411: 0-7, 16, 17, 32-37 |
| `gpio_mode(pin, mode)` | 0 input, 1 output, 2 input with pull-up |

The `brain_` functions return a negative number for a mistake: -1 wrong argument, -2 wrong order, -3 value out of range. A program has one learner.

[examples/brain_selftest.ghost](examples/brain_selftest.ghost) makes its own signals, learns from 300 rewards and then takes a 100-question test. It needs no sensor: `cargo run --locked -- run examples/brain_selftest.ghost`. [examples/teach.ghost](examples/teach.ghost) uses a real sensor and two buttons.

### ESP32-S3 without a board

[scripts/simulate-esp32s3.sh](scripts/simulate-esp32s3.sh) builds a program and boots it in [Espressif's QEMU](https://github.com/espressif/qemu/releases) through the real boot ROM. It also needs the [Xtensa GCC](https://github.com/espressif/crosstool-NG/releases) and `esptool`. QEMU does not model the ADC, so `teach.ghost` stops at its first sensor reading there. With a board, [scripts/flash-esp32s3.sh](scripts/flash-esp32s3.sh) writes the program to it.

## Run a sensor demo

Install stable Rust with Cargo. You also need a C compiler (`cc`), because the VM runs the same C learning library as the boards. No board or LLVM installation is needed.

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

- `tensor(n)` allocates a zeroed vector. Write it as `let name = tensor(n)`: a tensor cannot be copied, assigned, passed to a task or used in arithmetic. Use a literal length from 1 to 32,768. On boards each element occupies four bytes. Leave room for the rest of the stack and runtime.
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
| STM32F411 | LLVM Thumb-2 and ARM GCC | Linked firmware, driver register writes and the learning program on a PC | The firmware itself has not run on a chip or emulator |
| ESP32-C3 | LLVM RISC-V | RISC-V object generation | Linking with software floating point support, boot image and hardware |
| ESP32-S3 | C and Espressif GCC | Boot, serial output, timer, watchdogs and learning in QEMU | ADC, GPIO levels, I2C and hardware |
| ESP32 | C and Espressif GCC | Generated C syntax | Start-up code, linking, drivers and hardware |

The Xtensa path needs Espressif GCC and `esptool`. Several peripheral functions are stubs. `print` writes to UART0 on ESP32-S3 and to USART2 (PA2) on STM32F411, both at 115200 baud. ESP32 and ESP32-C3 discard it. Check startup code, memory layout and pin mappings for your board before using firmware. The [language guide](docs/ghost_language_guide.md) includes design sketches as well as implemented features.

## Verify a checkout

```sh
cargo test --locked
./scripts/check-backends.sh
```

The second command needs a C compiler, Clang and LLVM tools. It checks all examples, runs generated C and LLVM against the same expected results, builds STM32 firmware when the ARM toolchain is available, and boots ESP32-S3 firmware when Espressif QEMU is available. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to report a mismatch.
