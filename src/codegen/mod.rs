pub mod c_backend;
pub mod compile;
pub mod llvm;

use crate::ast::MemoryRegion;
use crate::ir::IrModule;

pub enum Target {
    Stm32f411,
    Esp32,
    Esp32s3,
    Esp32c3,
}

impl Target {
    pub fn from_str(s: &str) -> Option<Target> {
        match s {
            "stm32f411" | "stm32f4" => Some(Target::Stm32f411),
            "esp32s3" => Some(Target::Esp32s3),
            "esp32" => Some(Target::Esp32),
            "esp32c3" | "esp32c6" => Some(Target::Esp32c3),
            _ => None,
        }
    }

    pub fn llvm_triple(&self) -> &str {
        match self {
            Target::Stm32f411 => "thumbv7em-none-eabi",
            Target::Esp32 => "xtensa-esp32-none-elf",
            Target::Esp32s3 => "xtensa-esp32s3-none-elf",
            Target::Esp32c3 => "riscv32-unknown-none-elf",
        }
    }

    pub fn default_cpu(&self) -> &str {
        match self {
            Target::Stm32f411 => "cortex-m4",
            Target::Esp32 => "esp32",
            Target::Esp32s3 => "esp32s3",
            Target::Esp32c3 => "generic-rv32",
        }
    }

    pub fn is_arm(&self) -> bool {
        matches!(self, Target::Stm32f411)
    }
}

pub fn emit_llvm(module: &IrModule, target: &Target) -> String {
    llvm::emit(module, target)
}

pub fn emit_c(module: &IrModule) -> String {
    c_backend::emit(module)
}

pub fn memory_region_section(region: &MemoryRegion) -> String {
    match region {
        MemoryRegion::Sram => ".ghost.sram".to_string(),
        MemoryRegion::Psram => ".ghost.psram".to_string(),
        MemoryRegion::Flash => ".ghost.flash".to_string(),
        MemoryRegion::Heap => ".ghost.heap".to_string(),
        MemoryRegion::Arena(name) => format!(".ghost.arena.{}", name),
        MemoryRegion::None => ".bss".to_string(),
    }
}
