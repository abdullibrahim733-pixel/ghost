use std::path::{Path, PathBuf};
use std::process::Command;

use super::{emit_c, emit_llvm, Target};
use crate::ir::IrModule;

pub struct CompileResult {
    pub elf_path: PathBuf,
    pub bin_path: PathBuf,
}

/// Compile a Ghost IR module to an ELF binary for the given target.
///
/// Pipeline options:
/// - ARM targets: LLVM IR → llc (object) → arm-none-eabi-gcc (link) → llvm-objcopy (BIN)
/// - Xtensa targets (ESP32, ESP32-S3): C code → xtensa-*-elf-gcc (compile + link) → elf2bin
/// - RISC-V (ESP32-C3): LLVM IR → llc → lld → llvm-objcopy
pub fn compile_to_binary(
    module: &IrModule,
    target: &Target,
    name: &str,
    out_dir: &Path,
    opt_level: u8,
) -> Result<CompileResult, String> {
    match target {
        // Xtensa targets use C-based compilation (no LLVM Xtensa backend)
        Target::Esp32 | Target::Esp32s3 => {
            compile_c_based(module, target, name, out_dir, opt_level)
        }
        // ARM and RISC-V use LLVM
        _ => compile_llvm_based(module, target, name, out_dir, opt_level),
    }
}

/// C-based compilation path (for Xtensa ESP32/ESP32-S3)
fn compile_c_based(
    module: &IrModule,
    target: &Target,
    name: &str,
    out_dir: &Path,
    opt_level: u8,
) -> Result<CompileResult, String> {
    // Step 1: Emit C code
    let c_code = emit_c(module);
    let c_path = out_dir.join(format!("{}.c", name));
    std::fs::write(&c_path, &c_code).map_err(|e| format!("failed to write C code: {}", e))?;

    let runtime_dir = runtime_path(target)?;
    let opt_flag = format!("-O{}", opt_level.min(3));

    // Step 2: Find the compiler. The chip-named driver selects the matching core
    // and libgcc by itself. The unified name needs -mdynconfig for the same.
    let (chip_cc, dynconfig) = match target {
        Target::Esp32 => ("xtensa-esp32-elf-gcc", "-mdynconfig=xtensa_esp32.so"),
        Target::Esp32s3 => ("xtensa-esp32s3-elf-gcc", "-mdynconfig=xtensa_esp32s3.so"),
        _ => return Err("Unsupported target for C-based compilation".into()),
    };
    let runs = |c: &str| {
        Command::new(c)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    let cc = [chip_cc, "xtensa-esp-elf-gcc"]
        .into_iter()
        .find(|c| runs(c))
        .ok_or_else(|| format!(
            "no Xtensa compiler found for {}. Install the Espressif GCC toolchain and add its bin directory to PATH",
            target.default_cpu()
        ))?;

    let elf_path = out_dir.join(format!("{}.elf", name));
    let bin_path = out_dir.join(format!("{}.bin", name));

    // Step 3: Compile Ghost C code + runtime + startup → ELF
    let startup_s = runtime_dir.join("startup.s");
    let rt_c = runtime_dir.join("ghost_rt.c");
    let link_ld = runtime_dir.join("link.ld");

    let mut compile_cmd = Command::new(cc);
    compile_cmd
        .arg(&opt_flag)
        .args(C_FLAGS)
        .arg("-nostartfiles")
        .arg("-nostdlib")
        .arg("-Wl,--gc-sections")
        .arg("-Wl,--nmagic")
        .arg("-T")
        .arg(&link_ld)
        .arg("-o")
        .arg(&elf_path);

    // Include path for the runtime HAL header (ghost_rt.h)
    compile_cmd.arg("-I").arg(&runtime_dir);

    // The ABI must match Espressif's libgcc, which uses register windows.
    // -mlongcalls removes the limit on call distance.
    compile_cmd.arg("-mlongcalls");
    if matches!(target, Target::Esp32) {
        // The original ESP32's startup code still expects call0.
        compile_cmd.arg("-mabi=call0");
    }
    if cc != chip_cc {
        compile_cmd.arg(dynconfig);
    }

    // Add source files
    compile_cmd.arg(&c_path);

    if startup_s.exists() {
        compile_cmd.arg(&startup_s);
    }
    if rt_c.exists() {
        compile_cmd.arg(&rt_c);
    }

    compile_cmd.args(learn_sources());

    // Add linker flags for ESP32-S3 specific libraries if available
    // (libgcc is needed for integer division, etc.)
    compile_cmd.arg("-lgcc");

    let compile_output = compile_cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", cc, e))?;

    if !compile_output.status.success() {
        let stderr = String::from_utf8_lossy(&compile_output.stderr);
        return Err(format!("{} compile failed:\n{}", cc, stderr));
    }

    // The boot ROM requires a chip-specific image header. A flat objcopy
    // payload is not a bootable ESP image.
    let elf2image = |tool: &str| {
        Command::new(tool)
            .args(["--chip", target.default_cpu(), "elf2image"])
            .args(["--flash_mode", "dio", "--output"])
            .arg(&bin_path)
            .arg(&elf_path)
            .output()
    };
    // esptool 5 renamed the command; older installs only have esptool.py.
    let image = elf2image("esptool")
        .or_else(|_| elf2image("esptool.py"))
        .map_err(|e| format!("failed to run esptool: {e}"))?;
    if !image.status.success() {
        return Err(format!(
            "esptool elf2image failed: {}",
            String::from_utf8_lossy(&image.stderr)
        ));
    }
    if !matches!(std::fs::metadata(&bin_path), Ok(m) if m.len() > 0) {
        return Err("esptool did not produce a binary".into());
    }

    Ok(CompileResult { elf_path, bin_path })
}

/// LLVM-based compilation path (for ARM and RISC-V targets)
fn compile_llvm_based(
    module: &IrModule,
    target: &Target,
    name: &str,
    out_dir: &Path,
    opt_level: u8,
) -> Result<CompileResult, String> {
    let ir_path = out_dir.join(format!("{}.ll", name));
    let obj_path = out_dir.join(format!("{}.o", name));
    let elf_path = out_dir.join(format!("{}.elf", name));
    let bin_path = out_dir.join(format!("{}.bin", name));

    let llvm_ir = emit_llvm(module, target);
    std::fs::write(&ir_path, &llvm_ir).map_err(|e| format!("failed to write LLVM IR: {}", e))?;

    let triple = target.llvm_triple();
    let cpu = target.default_cpu();
    let opt_flag = format!("-O{}", opt_level.min(3));

    let llc_output = Command::new("llc")
        .arg(&opt_flag)
        .arg("-mtriple")
        .arg(triple)
        .arg("-mcpu")
        .arg(cpu)
        .arg("-filetype=obj")
        .arg(&ir_path)
        .arg("-o")
        .arg(&obj_path)
        .output()
        .map_err(|e| format!("failed to run llc: {}", e))?;

    if !llc_output.status.success() {
        let stderr = String::from_utf8_lossy(&llc_output.stderr);
        return Err(format!("llc failed: {}", stderr));
    }

    let runtime_dir = runtime_path(target)?;

    let startup_obj = obj_path.with_file_name("startup.o");
    let startup_s = runtime_dir.join("startup.s");
    if startup_s.exists() {
        let asm_output = Command::new("llvm-mc")
            .arg("-triple")
            .arg(triple)
            .arg("-mcpu")
            .arg(cpu)
            .arg("-filetype=obj")
            .arg(&startup_s)
            .arg("-o")
            .arg(&startup_obj)
            .output()
            .map_err(|e| format!("failed to run llvm-mc: {}", e))?;

        if !asm_output.status.success() {
            let stderr = String::from_utf8_lossy(&asm_output.stderr);
            return Err(format!("llvm-mc failed: {}", stderr));
        }
    }

    let rt_obj = obj_path.with_file_name("ghost_rt.o");
    let rt_c = runtime_dir.join("ghost_rt.c");
    if rt_c.exists() {
        let mut cc_cmd = if target.is_arm() {
            let mut cmd = Command::new("arm-none-eabi-gcc");
            cmd.arg("-mcpu=cortex-m4").arg("-mthumb");
            cmd
        } else {
            let mut cmd = Command::new("clang");
            cmd.arg("-target").arg(triple);
            cmd.arg(format!("-mcpu={}", cpu));
            cmd
        };
        let cc_output = cc_cmd
            .arg("-Os")
            .args(C_FLAGS)
            .arg("-c")
            .arg(&rt_c)
            .arg("-o")
            .arg(&rt_obj)
            .output()
            .map_err(|e| format!("failed to compile runtime C: {}", e))?;

        if !cc_output.status.success() {
            let stderr = String::from_utf8_lossy(&cc_output.stderr);
            return Err(format!("C runtime compile failed: {}", stderr));
        }
    }

    let mut learn_objs = Vec::new();
    if target.is_arm() {
        for src in learn_sources() {
            let obj = obj_path.with_file_name(src.with_extension("o").file_name().unwrap());
            let result = Command::new("arm-none-eabi-gcc")
                .args(["-mcpu=cortex-m4", "-mthumb", "-Os", "-c"])
                .args(C_FLAGS)
                .arg(&src)
                .arg("-o")
                .arg(&obj)
                .output()
                .map_err(|e| format!("failed to compile the learning library: {e}"))?;
            if !result.status.success() {
                return Err(format!(
                    "learning library compile failed: {}",
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
            learn_objs.push(obj);
        }
    }

    let link_ld = runtime_dir.join("link.ld");
    let linker = if target.is_arm() {
        "arm-none-eabi-gcc"
    } else {
        "ld.lld"
    };
    let mut link_cmd = Command::new(linker);
    if target.is_arm() {
        link_cmd.arg("-mcpu=cortex-m4").arg("-mthumb");
        link_cmd.arg("-nostdlib").arg("-Wl,-T").arg(&link_ld);
        link_cmd.arg("-Wl,--gc-sections").arg("-Wl,--nmagic");
        link_cmd.arg("-o").arg(&elf_path);
        link_cmd.arg(&obj_path);
        if startup_s.exists() {
            link_cmd.arg(&startup_obj);
        }
        if rt_obj.exists() {
            link_cmd.arg(&rt_obj);
        }
        link_cmd.args(&learn_objs);
        link_cmd.arg("-lgcc");
    } else {
        link_cmd
            .arg("-T")
            .arg(&link_ld)
            .arg("-o")
            .arg(&elf_path)
            .arg("--gc-sections")
            .arg("--nmagic")
            .arg(&obj_path);
        if startup_s.exists() {
            link_cmd.arg(&startup_obj);
        }
        if rt_obj.exists() {
            link_cmd.arg(&rt_obj);
        }
    }

    let link_output = link_cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", linker, e))?;

    if !link_output.status.success() {
        let stderr = String::from_utf8_lossy(&link_output.stderr);
        return Err(format!("linker failed: {}", stderr));
    }

    let objcopy_output = Command::new("llvm-objcopy")
        .arg("-O")
        .arg("binary")
        .arg(&elf_path)
        .arg(&bin_path)
        .output()
        .map_err(|e| format!("failed to run llvm-objcopy: {}", e))?;

    if !objcopy_output.status.success() {
        let stderr = String::from_utf8_lossy(&objcopy_output.stderr);
        return Err(format!("llvm-objcopy failed: {}", stderr));
    }

    Ok(CompileResult { elf_path, bin_path })
}

/// Every function gets its own section so unused ones are dropped at link time.
const C_FLAGS: [&str; 4] = [
    "-std=gnu11",
    "-ffreestanding",
    "-ffunction-sections",
    "-fdata-sections",
];

fn learn_sources() -> [PathBuf; 2] {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("runtime/learn");
    [dir.join("ghost_learn.c"), dir.join("ghost_brain.c")]
}

fn runtime_path(target: &Target) -> Result<PathBuf, String> {
    let dir = match target {
        Target::Stm32f411 => "runtime/stm32f411",
        Target::Esp32 => "runtime/esp32",
        Target::Esp32s3 => "runtime/esp32s3",
        Target::Esp32c3 => "runtime/esp32c3",
    };
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);
    if !path.exists() {
        return Err(format!("runtime directory not found: {}", path.display()));
    }
    Ok(path)
}
