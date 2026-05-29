pub mod llvm;
pub mod c_backend;
pub mod compile;

use crate::ir::IrModule;
use crate::ast::MemoryRegion;

pub enum Target {
    Stm32f411,
    Esp32s3,
}

impl Target {
    pub fn from_str(s: &str) -> Option<Target> {
        match s {
            "stm32f411" | "stm32f4" => Some(Target::Stm32f411),
            "esp32s3" | "esp32" => Some(Target::Esp32s3),
            _ => None,
        }
    }

    pub fn llvm_triple(&self) -> &str {
        match self {
            Target::Stm32f411 => "thumbv7em-none-eabi",
            Target::Esp32s3 => "xtensa-esp32s3-none-elf",
        }
    }

    pub fn default_cpu(&self) -> &str {
        match self {
            Target::Stm32f411 => "cortex-m4",
            Target::Esp32s3 => "esp32s3",
        }
    }
}

pub fn emit_llvm(module: &IrModule, target: &Target) -> String {
    llvm::emit(module, target)
}

pub fn emit_c(module: &IrModule) -> String {
    c_backend::emit(module)
}

pub fn memory_region_section(region: &MemoryRegion) -> &'static str {
    match region {
        MemoryRegion::Sram => ".ghost.sram",
        MemoryRegion::Psram => ".ghost.psram",
        MemoryRegion::Flash => ".ghost.flash",
        MemoryRegion::None => ".bss",
    }
}
