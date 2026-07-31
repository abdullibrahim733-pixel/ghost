# Ghost — Embedded Edge AI Language

Ghost is a systems language for building adaptive embedded AI on microcontrollers (STM32F411). It combines deterministic compilation with runtime plasticity — neural-inspired weight adaptation that runs directly on the device.

## Quick Start

### Prerequisites

- Rust 1.70+ (`rustup`)
- LLVM 18 toolchain (`llc`, `llvm-mc`, `llvm-objcopy`, `clang`)
- `arm-none-eabi-gcc` (for ARM bare-metal targets)

### Setup

```bash
# Source the environment (finds LLVM tools in snap kf6-core24)
source setup_env.sh

# Build the compiler
cargo build --release
```

### Usage

```
ghc <command> [options] <file.ghost>
```

| Command   | Description                              |
|-----------|------------------------------------------|
| `run`     | Interpret via built-in VM                |
| `llvm`    | Emit LLVM IR to stdout                   |
| `c`       | Emit C code to stdout                    |
| `build`   | Compile to .bin for target               |
| `flash`   | Flash binary via OpenOCD / esptool.py    |
| `new`     | Scaffold a new project                   |

**Examples:**

```bash
# Run in the VM (host-side testing, no hardware needed)
cargo run -- run examples/hello.ghost

# Edge AI learning demo (works in VM)
cargo run -- run examples/learner.ghost

# Compile for STM32F411
cargo run -- build examples/blink.ghost --target stm32f411

# Create a new project
cargo run -- new my_project
```

### Build Pipeline

```
.ghost → IR → LLVM IR → llc → .o → arm-none-eabi-gcc → .elf → objcopy → .bin
```

- `llc` compiles LLVM IR to a Thumb-2 object
- `llvm-mc` assembles the startup vector table
- `arm-none-eabi-gcc` compiles the C runtime shim and links the final ELF (replaces missing `ld.lld`)
- `llvm-objcopy` extracts a raw `.bin` for flashing

## Targets

| Target       | `--target`     | Arch      | Status       | Toolchain                 |
|--------------|----------------|-----------|--------------|---------------------------|
| STM32F411    | `stm32f411`    | ARMv7E-M  | **Working**  | snap LLVM + arm-none-eabi-gcc |
| ESP32-C3     | `esp32c3`      | RISC-V    | Blocked      | needs `riscv32-unknown-elf-ld` |
| ESP32        | `esp32`        | Xtensa LX6 | Blocked     | needs Espressif LLVM fork |
| ESP32-S3     | `esp32s3`      | Xtensa LX7 | Blocked     | needs Espressif LLVM fork |

**Known limitation:** `sudo apt-get` is unavailable in this environment, preventing installation of `binutils-riscv64-unknown-elf` (for RISC-V linking) and the Espressif LLVM fork (for Xtensa codegen).

## Language

Full documentation: [docs/ghost_language_guide.md](docs/ghost_language_guide.md)

### Hello World

```
task main() {
    println("Hello from Ghost!")
}
```

### Edge AI Learning Loop

```
async task main()
    let w = tensor(3)
    changeable epoch = 0

    loop
        if epoch >= 10
            break

        reward w by 0.5
        mutate_lifecycle w by 0.01

        epoch = epoch + 1
        w.show()
        wait 200
```

## Ghost 2.0 — Strategic Pillars

Ghost development is organized around four pillars that make it a specialized platform for adaptive embedded systems, not just another language:

### Deterministic Intelligence
- First-class reinforcement learning semantics (`reward`, `punish`, `mutate_lifecycle`)
- Predictable, bounded execution
- Compile-time guarantees where feasible

### Hardware Awareness
- Peripheral-safe APIs (type-safe pin/register access)
- Memory-region awareness
- Real-time scheduling support
- Target support: STM32F411 (working), ESP32-C3 (experimental), ESP32 / ESP32-S3 (blocked)

### Edge AI
- Native tensor types with hardware-sized quantization
- INT8/INT4 inference engine
- Model import from TFLite / ONNX (planned)

### Verification
- Static timing analysis (WCET)
- Stack depth analysis
- Power estimation
- Peripheral validation
- Concurrency race detection
