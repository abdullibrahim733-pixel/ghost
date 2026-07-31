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

    // Step 2: Determine the C compiler based on target.
    // IDF 5.x+ ships a unified toolchain: `xtensa-esp-elf-gcc` (covers esp32/s2/s3).
    // Legacy pre-5.x toolchains used per-target names; try unified first, then legacy.
    let (cc, _triple_flag) = match target {
        Target::Esp32 | Target::Esp32s3 => ("xtensa-esp-elf-gcc", ""),
        _ => return Err("Unsupported target for C-based compilation".into()),
    };
    let cc_legacy = match target {
        Target::Esp32 => Some("xtensa-esp32-elf-gcc"),
        Target::Esp32s3 => Some("xtensa-esp32s3-elf-gcc"),
        _ => None,
    };

    // Check if toolchain exists (try unified name, then legacy)
    let cc_available: Option<&str> = [Some(cc), cc_legacy].into_iter().flatten().find(|c| {
        Command::new(c)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    });
    let cc = cc_available.unwrap_or_else(|| {
        // Neither found — report the recommended install path
        eprintln!(
            "error: no Xtensa toolchain found. Install ESP-IDF toolchain:\n  \
             esp-idf (recommended): https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/get-started/\n  \
             Or standalone: https://github.com/espressif/crosstool-NG/releases\n  \
             Or run: ~/Projects/ghost/scripts/install-esp32s3-toolchain.sh"
        );
        std::process::exit(1);
    });

    let elf_path = out_dir.join(format!("{}.elf", name));
    let bin_path = out_dir.join(format!("{}.bin", name));

    // Step 3: Compile Ghost C code + runtime + startup → ELF
    let startup_s = runtime_dir.join("startup.s");
    let rt_c = runtime_dir.join("ghost_rt.c");
    let link_ld = runtime_dir.join("link.ld");

    let mut compile_cmd = Command::new(cc);
    compile_cmd
        .arg(&opt_flag)
        .arg("-ffunction-sections")
        .arg("-fdata-sections")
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

    // Xtensa-specific flags: call0 ABI (simpler bare-metal startup, no
    // register-window machinery) and long calls (call0 has a limited range;
    // -mlongcalls relaxes call/branch sequences to l32r).
    //
    // Core selection: the unified xtensa-esp-elf toolchain has no -mcpu flag;
    // the target core is selected via -mdynconfig=<path>/xtensa_esp32s3.so.
    // The .so lives in <toolchain_root>/lib/, where toolchain_root is two
    // dirs up from the gcc binary (bin/ → root/).
    match target {
        Target::Esp32 | Target::Esp32s3 => {
            compile_cmd.arg("-mabi=call0").arg("-mlongcalls");
            // Resolve compiler path: `which cc` then canonicalize
            let cc_resolved = Command::new("which")
                .arg(cc)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .and_then(|p| std::fs::canonicalize(&p).ok())
                .unwrap_or_else(|| std::path::PathBuf::from(cc));
            let dyn_name = match target {
                Target::Esp32 => "xtensa_esp32.so",
                _ => "xtensa_esp32s3.so",
            };
            // <root>/lib/<dyn_name> — root is two levels up from bin/<cc>
            if let Some(root) = cc_resolved.parent().and_then(|p| p.parent()) {
                let dyn_path = root.join("lib").join(dyn_name);
                if dyn_path.exists() {
                    compile_cmd.arg(format!("-mdynconfig={}", dyn_path.display()));
                }
            }
        }
        _ => {}
    }

    // Add source files
    compile_cmd.arg(&c_path);

    if startup_s.exists() {
        compile_cmd.arg(&startup_s);
    }
    if rt_c.exists() {
        compile_cmd.arg(&rt_c);
    }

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

    // Step 4: Convert ELF to flashable image.
    // ESP32-S3 ROM bootloader requires an image header (magic 0xE9) — esptool
    // elf2image generates this. objcopy is only a fallback for raw payloads.
    let objcopy_names = ["xtensa-esp-elf-objcopy", "xtensa-esp32s3-elf-objcopy"];
    let objcopy = objcopy_names.iter().find(|n| {
        Command::new(n)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    });

    if let Some(objcopy) = objcopy {
        // Try esptool elf2image first (produces bootable image with header)
        let esptool_ok = Command::new("esptool.py")
            .args([
                "--chip",
                "esp32s3",
                "elf2image",
                "--flash_mode",
                "dio",
                "--flash_size",
                "16MB",
                "--flash_freq",
                "80m",
            ])
            .arg(&elf_path)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if esptool_ok {
            // esptool writes <elf>.bin next to the ELF — which may BE bin_path.
            // Copying a file onto itself truncates it to 0 bytes, so skip the
            // copy when the paths are identical.
            let image = elf_path.with_extension("bin");
            if image.exists() && image != bin_path {
                std::fs::copy(&image, &bin_path)
                    .map_err(|e| format!("failed to copy flash image: {e}"))?;
            }
        } else {
            // Fall back to raw objcopy (payload only, no header)
            let objcopy_output = Command::new(objcopy)
                .arg("-O")
                .arg("binary")
                .arg(&elf_path)
                .arg(&bin_path)
                .output()
                .map_err(|e| format!("failed to run objcopy: {e}"))?;

            if !objcopy_output.status.success() {
                let stderr = String::from_utf8_lossy(&objcopy_output.stderr);
                return Err(format!("objcopy failed: {stderr}"));
            }
        }
    } else if Command::new("esptool.py").arg("version").output().is_ok() {
        // Only esptool available — use it directly
        let esptool_output = Command::new("esptool.py")
            .args([
                "--chip",
                "esp32s3",
                "elf2image",
                "--flash_mode",
                "dio",
                "--flash_size",
                "16MB",
                "--flash_freq",
                "80m",
            ])
            .arg(&elf_path)
            .output()
            .map_err(|e| format!("failed to run esptool.py: {e}"))?;

        if !esptool_output.status.success() {
            let stderr = String::from_utf8_lossy(&esptool_output.stderr);
            return Err(format!("esptool.py elf2image failed: {stderr}"));
        }
        let image = elf_path.with_extension("bin");
        if image.exists() && image != bin_path {
            std::fs::copy(&image, &bin_path)
                .map_err(|e| format!("failed to copy flash image: {e}"))?;
        }
    } else {
        return Err(
            "No Xtensa objcopy or esptool.py found. Install the Xtensa toolchain \
             (scripts/install-esp32s3-toolchain.sh) or esptool (pip install esptool)."
                .into(),
        );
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

    let link_ld = runtime_dir.join("link.ld");
    let linker = if target.is_arm() {
        "arm-none-eabi-gcc"
    } else {
        "ld.lld"
    };
    let mut link_cmd = Command::new(linker);
    if target.is_arm() {
        link_cmd.arg("-mcpu=cortex-m4").arg("-mthumb");
        link_cmd.arg("-nostartfiles").arg("-Wl,-T").arg(&link_ld);
        link_cmd.arg("-Wl,--gc-sections").arg("-Wl,--nmagic");
        link_cmd.arg("-o").arg(&elf_path);
        link_cmd.arg(&obj_path);
        if startup_s.exists() {
            link_cmd.arg(&startup_obj);
        }
        if rt_obj.exists() {
            link_cmd.arg(&rt_obj);
        }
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
