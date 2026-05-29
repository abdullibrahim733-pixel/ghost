use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ir::IrModule;
use super::{emit_llvm, Target};

pub struct CompileResult {
    pub elf_path: PathBuf,
    pub bin_path: PathBuf,
}

/// Compile a Ghost IR module to an ELF binary for the given target.
///
/// Pipeline: IR text → llc (object) → lld (ELF) → objcopy (BIN)
pub fn compile_to_binary(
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
    std::fs::write(&ir_path, &llvm_ir)
        .map_err(|e| format!("failed to write LLVM IR: {}", e))?;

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
        let cc_output = Command::new("clang")
            .arg("-target")
            .arg(triple)
            .arg(format!("-mcpu={}", cpu))
            .arg("-mthumb")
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
    let mut link_cmd = Command::new("ld.lld");
    link_cmd.arg("-T")
        .arg(&link_ld)
        .arg("-o")
        .arg(&elf_path)
        .arg("--gc-sections")
        .arg("--nmagic")
        .arg(&obj_path)
        .arg(&startup_obj);

    if rt_obj.exists() {
        link_cmd.arg(&rt_obj);
    }

    let link_output = link_cmd.output()
        .map_err(|e| format!("failed to run lld: {}", e))?;

    if !link_output.status.success() {
        let stderr = String::from_utf8_lossy(&link_output.stderr);
        return Err(format!("lld failed: {}", stderr));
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
        Target::Esp32s3 => "runtime/esp32s3",
    };
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);
    if !path.exists() {
        return Err(format!("runtime directory not found: {}", path.display()));
    }
    Ok(path)
}
