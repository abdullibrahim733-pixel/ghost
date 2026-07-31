# Ghost Language Guide v0.1

> Embedded edge AI language with built-in plasticity (on-device reinforcement learning)

## Table of Contents

1. [Introduction](#introduction)
2. [Installation](#installation)
3. [Getting Started](#getting-started)
4. [Language Syntax](#language-syntax)
   - [Comments](#comments)
   - [Imports](#imports)
   - [Variables](#variables)
   - [Types](#types)
   - [Expressions & Operators](#expressions--operators)
   - [Control Flow](#control-flow)
   - [Functions (Tasks)](#functions-tasks)
   - [Structs](#structs)
   - [Concurrency](#concurrency)
   - [Plasticity (AI Learning)](#plasticity-ai-learning)
   - [Built-in Functions](#built-in-functions)
5. [CLI Reference](#cli-reference)
6. [Targets & Hardware](#targets--hardware)
7. [Examples](#examples)

---

## Introduction

Ghost is a domain-specific language for **embedded edge AI** development. It targets microcontrollers (STM32F4, ESP32-C3) and provides:

- **Python-like syntax** with indentation-based blocks
- **Static typing** with hardware-aware types (`Pin<Port, Mode>`, `tensor<T, Shape>`)
- **Built-in plasticity** — on-device reinforcement learning via `reward`, `punish`, and `mutate_lifecycle` statements
- **Async task model** for concurrent sensor pipelines
- **Compiles to native code** via LLVM (ARM Thumb-2, RISC-V)
- **Host VM** for testing on your development machine without hardware

### Design Philosophy

Ghost treats hardware peripherals as **first-class language constructs**, not library calls. Pin configurations, clock settings, and memory regions are expressed in the type system, catching configuration errors at compile time rather than at runtime with a logic analyzer.

### Strategic Pillars (Ghost 2.0)

| Pillar | Focus |
|--------|-------|
| **Deterministic Intelligence** | First-class RL semantics, predictable execution, compile-time guarantees |
| **Hardware Awareness** | Peripheral-safe APIs, memory-region awareness, real-time scheduling |
| **Edge AI** | Native tensors, quantization, efficient inference, model import/export |
| **Verification** | WCET analysis, stack analysis, power estimation, peripheral validation, concurrency checks |

---

## Installation

### Prerequisites

- Rust 1.70+
- LLVM 19+ with ARM target support (`llvm-config`, `llc`)
- For embedded development: `arm-none-eabi-gcc`, `openocd`

### Build from Source

```bash
git clone <repo> ghost
cd ghost
cargo build --release
sudo cp target/release/ghc /usr/local/bin/
```

### Verify Installation

```bash
ghc --version
```

---

## Getting Started

### Create a New Project

```bash
ghc new my_project
cd my_project
```

This creates `src/main.ghost` with a template project.

### Run on Host VM

```bash
ghc run src/main.ghost
```

### Build for Embedded Target

```bash
ghc build src/main.ghost --target stm32f411
```

### Flash to Device

```bash
ghc flash output.bin --target stm32f411 --port /dev/ttyACM0
```

### Debug with Token Dump

```bash
ghc tokens src/main.ghost    # show token stream
ghc ast src/main.ghost       # show parsed AST
ghc ir src/main.ghost        # show intermediate representation
ghc llvm src/main.ghost      # show LLVM IR
ghc c src/main.ghost         # show C codegen
```

---

## Language Syntax

### Comments

```ghost
# This is a line comment
# Comments start with # and go to end of line
```

### Imports (Pull)

```ghost
pull hardware.pins
pull hardware.sdcard
pull network.lora
```

The `pull` keyword imports external modules. Paths are dot-separated. Module resolution is planned for a future release.

### Variables

```ghost
# Immutable variable (let)
let x = 42
let name = "Ghost"
let pi = 3.14159
let is_active = true

# Mutable variable (changeable)
changeable counter = 0
counter = counter + 1

# Explicit type annotation
let value: f32 = 3.14
changeable index: u8 = 0

# Memory region annotation (for embedded targets)
let buffer: tensor<f32, [256]> inside sram
let model: tensor<u8, [1024]> inside flash
```

**Variable Keywords:**

| Keyword | Description |
|---|---|
| `let` | Immutable binding |
| `changeable` | Mutable binding |
| `let ... inside <region>` | Allocate in specific memory region |
| `static` | Compile-time constant |

**Memory Regions:**

| Region | Description |
|---|---|
| `sram` | On-chip SRAM (fast, limited) |
| `psram` | External PSRAM (slower, larger) |
| `flash` | Flash memory (read-only after programming) |

### Types

#### Primitive Types

| Type | Description |
|---|---|
| `u8`, `u16`, `u32`, `u64` | Unsigned integers |
| `i8`, `i16`, `i32`, `i64` | Signed integers |
| `f32` | 32-bit float |
| `f64` | 64-bit float |
| `bool` | Boolean (`true` / `false`) |

#### Tensor Types

```ghost
let scalar: tensor<f32, [1]>       # 1D tensor with 1 element
let vector: tensor<f32, [3]>       # 1D tensor with 3 elements
let matrix: tensor<f32, [4, 4]>    # 2D 4x4 tensor
let image: tensor<u8, [28, 28, 1]> # 3D tensor (height, width, channels)
```

Tensor shapes are part of the type. Shape mismatches are caught at compile time.

#### Pin Types (Hardware)

```ghost
# Pin<Port, PinNumber, Mode>
let led: Pin<GPIOA, 5, Output>
let button: Pin<GPIOB, 3, Input>
let spi_sck: Pin<GPIOA, 5, AltFunc<SPI1_SCK>>
```

Pin types carry the port, pin number, and operating mode. Invalid mode combinations are compile-time errors when SVD support is available.

#### Reference & Compound Types

```ghost
# Reference
let ptr: &f32 = &value

# Tuple
let pair: (u8, f32) = (1, 3.14)

# Function type
let handler: (u8) -> bool

# Array
let arr: [u8; 4] = [1, 2, 3, 4]
```

### Expressions & Operators

#### Arithmetic

| Operator | Description |
|---|---|
| `+` | Addition |
| `-` | Subtraction |
| `*` | Multiplication |
| `/` | Division |
| `%` | Modulo |

#### Comparison

| Operator | Description |
|---|---|
| `==` | Equal |
| `!=` | Not equal |
| `<` | Less than |
| `<=` | Less than or equal |
| `>` | Greater than |
| `>=` | Greater than or equal |

#### Logical & Bitwise

| Operator | Description |
|---|---|
| `&&` | Logical AND |
| `\|\|` | Logical OR |
| `!` | Logical NOT |
| `&` | Bitwise AND |
| `\|` | Bitwise OR |
| `^` | Bitwise XOR |
| `~` | Bitwise NOT |

#### Operator Precedence (lowest to highest)

| Level | Operators |
|---|---|
| 1 | `\|\|` |
| 2 | `&&` |
| 3 | `==`, `!=` |
| 4 | `<`, `<=`, `>`, `>=` |
| 5 | `\|` (bitwise) |
| 6 | `^` |
| 7 | `&` (bitwise) |
| 8 | `+`, `-` |
| 9 | `*`, `/`, `%` |
| 10 | Unary `-`, `!`, `~` |

#### Field Access & Method Calls

```ghost
# Field access
obj.field

# Method call
obj.method(arg1, arg2)

# Indexing
tensor[0, 1]
```

### Control Flow

#### If / Elif / Else

```ghost
if x > 10
    println("x is large")
elif x > 5
    println("x is medium")
else
    println("x is small")
```

#### Loop

```ghost
changeable i = 0
loop
    if i >= 10
        break
    print(i)
    i = i + 1
```

Loop supports `break` and `continue`.

#### Return

```ghost
async task compute(x: f32) -> f32
    return x * x
```

### Functions (Tasks)

Tasks are async functions that can be spawned and run concurrently.

```ghost
async task main()
    println("Hello from Ghost!")

async task read_sensor() -> f32
    let raw = random()
    return raw * 100.0

async task process(input: f32, threshold: f32)
    if input > threshold
        reward model by 0.1
```

**Task Parameters:**

```ghost
async task my_task(
    x: f32,          # typed parameter
    y: u8 inside sram  # with memory region
)
```

### Structs

```ghost
structure SensorData
    temperature: f32 = 25.0    # with default value
    changeable humidity: f32   # mutable field
    id: u8                     # immutable field
```

Struct fields support:
- Type annotations
- Default values
- Mutable fields (`changeable`)

### Concurrency

#### Spawning Tasks

```ghost
run sensor_task()
run logger_task(data)
```

The `run` statement spawns an async task. Tasks run concurrently in the VM. On embedded targets, tasks can map to interrupt-driven execution or a cooperative scheduler.

#### Wait (Delay)

```ghost
wait 500    # wait 500 milliseconds
```

### Plasticity (AI Learning)

Ghost's unique feature: **on-device reinforcement learning** with language-level primitives.

#### Reward

```ghost
# Reward a tensor (strengthen weights)
reward model_weights by 0.5

# Reward with activation matching
reward neuron matching_pathways_for input_signal by 0.1
```

Increases tensor weights by `learning_rate * amount`, simulating positive reinforcement.

#### Punish

```ghost
# Punish a tensor (weaken weights)
punish model_weights by 0.1

# Punish with activation matching
punish neuron matching_pathways_for error_signal by 0.05
```

Decreases tensor weights by `learning_rate * amount`, simulating negative reinforcement.

#### Mutate Lifecycle

```ghost
# Prune and reinitialize small weights
mutate_lifecycle model_weights by 0.01
```

Weights with absolute value below the threshold are reinitialized (pruned and regrown), mimicking neuroplasticity.

#### Complete Learning Loop

```ghost
async task main()
    let weights = tensor(4)
    changeable epoch = 0

    loop
        if epoch >= 100
            break

        # Forward pass
        let prediction = predict(weights, input_data)
        let error = target - prediction

        # Learning step
        if error > 0.01
            reward weights by error
        else
            punish weights by 0.01

        # Structural plasticity
        mutate_lifecycle weights by 0.05

        epoch = epoch + 1
        wait 10
```

### Built-in Functions

| Function | Signature | Description |
|---|---|---|
| `print` | `print(...)` | Print values without newline |
| `println` | `println(...)` | Print values with newline |
| `read_line` | `read_line() -> string` | Read a line from stdin |
| `random` | `random() -> f64` | Random float in [0, 1) |
| `random_int` | `random_int(max: i64) -> i64` | Random integer in [0, max) |
| `tensor` | `tensor(dim1, dim2, ...) -> tensor` | Create a zero-initialized tensor |

**Tensor Methods:**

| Method | Description |
|---|---|
| `.show()` or `.print()` | Print tensor contents |
| `.shape()` | Returns tensor shape as tensor |
| `.sum()` | Returns sum of all elements |
| `.mean()` | Returns mean of all elements |

---

## CLI Reference

```bash
ghc <COMMAND> [OPTIONS]
```

### Commands

| Command | Description |
|---|---|
| `build` | Compile a Ghost source file |
| `new` | Create a new Ghost project |
| `run` | Compile and run on the host VM |
| `flash` | Flash binary to device |
| `tokens` | Show token stream (debug) |
| `ast` | Show parsed AST (debug) |
| `ir` | Show intermediate representation (debug) |
| `llvm` | Emit LLVM IR |
| `c` | Emit C code |

### Build Options

```
ghc build <input> [OPTIONS]

Options:
    --target <TRIPLE>     Target (stm32f411, esp32s3) [default: stm32f411]
    --opt <LEVEL>         Optimization level 0-3 [default: 2]
    -o, --output <PATH>   Output file path
    --emit-llvm           Emit LLVM IR instead of binary
    --emit-c              Emit C code instead of binary
```

### Run Options

```
ghc run <input> [OPTIONS]

Options:
    --entry <FUNCTION>    Entry point function [default: main]
    -v, --verbose         Show execution trace
```

---

## Targets & Hardware

### Supported Targets

| Target | Triple | CPU | Memory |
|---|---|---|---|
| `stm32f411` | `thumbv7em-none-eabi` | Cortex-M4 | 512K Flash, 128K SRAM |
| `esp32s3` | `xtensa-esp32s3-none-elf` | Xtensa LX7 | 512K SRAM, 16MB PSRAM |

### Memory Architecture

| Region | Description | Typical Size |
|---|---|---|
| `.ghost.flash` | Read-only data (models, constants) | Up to flash size |
| `.ghost.sram` | Fast read-write data | 64K–512K |
| `.ghost.psram` | External PSRAM (large allocations) | 2MB–16MB |

---

## Examples

### Hello World

```ghost
async task main()
    println("Hello from Ghost!")
    println("Running on Linux via the Ghost VM")

    let name = "Ghost"
    let version = 1
    print("Language: ")
    println(name)

    let r = random()
    print("random() = ")
    println(r)
```

Run: `ghc run examples/hello.ghost`

### Blink (Embedded Pattern)

```ghost
async task toggle(pin)
    if pin == 1
        println("GPIO1: HIGH")
    else
        println("GPIO1: LOW")

async task main()
    changeable count = 0

    loop
        count = count + 1
        if count > 5
            break

        toggle(1)
        wait 500
        toggle(0)
        wait 500
```

Run: `ghc run examples/blink.ghost`

### AI Training Loop

```ghost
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

Run: `ghc run examples/learner.ghost`

---

## Project Status — Ghost 2.0 Roadmap

Development is organized around four strategic pillars:

### Deterministic Intelligence
- **Working:** `reward`, `punish`, `mutate_lifecycle` in VM and codegen
- **In progress:** Bounded iteration, compile-time loop bound analysis
- **Planned:** Formal WCET guarantees for RL update loops

### Hardware Awareness
- **Working:** STM32F411 full pipeline (binary output, flash)
- **Experimental:** ESP32-C3 (RISC-V codegen, linker pipeline)
- **Blocked:** ESP32 / ESP32-S3 (Xtensa — needs Espressif LLVM fork)
- **Planned:** Peripheral-safe HAL (GPIO, I2C, SPI, UART, timers, ADC), real-time task scheduling, SVD-driven chip models

### Edge AI
- **Working:** `tensor<T, N>` type with dynamic shape, host-side training loop in VM
- **Planned:** INT8/INT4 quantization engine, TFLite model import, ONNX model import, flash-deployed inference

### Verification
- **Planned:** Static timing analysis (WCET), stack depth analysis, power estimation, peripheral validation, concurrency race detection
