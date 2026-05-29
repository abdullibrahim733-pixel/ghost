# Ghost — Embedded Edge AI Language

Ghost is a systems language for building adaptive embedded AI on microcontrollers (STM32F411, ESP32-S3). It combines deterministic compilation with runtime plasticity — neural-inspired weight adaptation that runs directly on the device.

## Quick Start

### Prerequisites

- Rust 1.75+ (`rustup`)
- LLVM 22 toolchain (`llc`, `lld`, `llvm-mc`, `llvm-objcopy`)
- `clang` (for compiling the C runtime shim)

On Arch Linux:

```bash
sudo pacman -S llvm lld clang rustup
rustup default stable
```

### Build

```bash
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
# Run in the VM
cargo run -- run examples/hello.ghost

# Compile for STM32F411
cargo run -- build examples/blink.ghost

# Create a new project
cargo run -- new my_project
```

### Build Pipeline

```
.ghost → IR → LLVM IR → llc → .o → ld.lld → .elf → objcopy → .bin
```

- `llc` compiles LLVM IR to a Thumb-2 object
- `llvm-mc` assembles the startup vector table
- `clang` compiles the C runtime shim (SysTick, GPIO, plasticity stubs)
- `ld.lld` links with a target-specific linker script
- `llvm-objcopy` extracts a raw `.bin` for flashing

## Language

Full documentation: [docs/ghost_language_guide.md](docs/ghost_language_guide.md)

### Hello World

```rust
task main() {
    println("Hello from Ghost!")
}
```

### Blink (simulated)

```rust
task toggle(pin: i32) {
    if pin == 1 {
        println("GPIO1: HIGH")
    } else {
        println("GPIO1: LOW")
    }
}

task main() {
    led := 1
    count := 0

    loop {
        count = count + 1
        if count > 5 {
            println("Blink complete!")
        }

        toggle(led)
        wait 500 ms
        toggle(0)
        wait 500 ms
    }
}
```

## Targets

| Target       |  `--target`     | Flash tool | Runtime            |
|--------------|-----------------|------------|--------------------|
| STM32F411    | `stm32f411`     | OpenOCD    | `runtime/stm32f411`|
| ESP32-S3     | `esp32s3`       | esptool.py | TBD                |

## Project Status

Phase 1 (LLVM backend) is functional. See the full documentation for the roadmap.
