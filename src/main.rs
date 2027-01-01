use std::fs;
use std::path::PathBuf;
use std::process;

use clap::{Parser as ClapParser, Subcommand};

#[derive(ClapParser)]
#[command(
    name = "ghc",
    version = "0.1.0",
    about = "Ghost embedded edge AI language compiler"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build a Ghost source file
    Build {
        /// Path to the Ghost source file
        input: PathBuf,
        /// Target triple (e.g., stm32f411, esp32s3)
        #[arg(long, default_value = "stm32f411")]
        target: String,
        /// Optimization level (0-3, default 2)
        #[arg(long, default_value_t = 2)]
        opt: u8,
        /// Output file path
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Emit LLVM IR instead of binary
        #[arg(long)]
        emit_llvm: bool,
        /// Emit C code instead of binary
        #[arg(long)]
        emit_c: bool,
    },
    /// Create a new Ghost project
    New {
        /// Project name
        name: String,
    },
    /// Flash binary to device
    Flash {
        /// Binary file to flash
        input: PathBuf,
        /// Target device (e.g., stm32f411, esp32s3)
        #[arg(long, default_value = "stm32f411")]
        target: String,
        /// Serial port
        #[arg(long)]
        port: Option<String>,
    },
    /// Parse and dump tokens (debug)
    Tokens {
        /// Path to Ghost source file
        input: PathBuf,
    },
    /// Parse and dump AST (debug)
    Ast {
        /// Path to Ghost source file
        input: PathBuf,
    },
    /// Type-check and dump IR (debug)
    Ir {
        /// Path to Ghost source file
        input: PathBuf,
        /// Target triple
        #[arg(long, default_value = "stm32f411")]
        target: String,
    },
    /// Emit LLVM IR (debug)
    Llvm {
        /// Path to Ghost source file
        input: PathBuf,
        /// Target triple
        #[arg(long, default_value = "stm32f411")]
        target: String,
    },
    /// Emit C code (debug)
    C {
        /// Path to Ghost source file
        input: PathBuf,
    },
    /// Compile and run a Ghost program on the host OS VM
    Run {
        /// Path to the Ghost source file
        input: PathBuf,
        /// Entry point function (default: main)
        #[arg(long, default_value = "main")]
        entry: String,
        /// Verbose mode (show execution trace)
        #[arg(long, short)]
        verbose: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Build {
            input,
            target,
            opt,
            output,
            emit_llvm,
            emit_c,
        } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };

            if emit_llvm {
                match ghc::compile_full(&source, "main", &target) {
                    Ok(result) => {
                        let out_path = output.unwrap_or_else(|| {
                            let mut p = input.clone();
                            p.set_extension("ll");
                            p
                        });
                        fs::write(&out_path, &result.llvm_ir).unwrap();
                        println!(
                            "✓ emitted LLVM IR to {} ({}, {} bytes)",
                            out_path.display(),
                            result.target,
                            out_path.metadata().map(|m| m.len()).unwrap_or(0),
                        );
                    }
                    Err(errors) => {
                        for err in &errors {
                            eprintln!("error: {}", err);
                        }
                        process::exit(1);
                    }
                }
            } else if emit_c {
                match ghc::compile_full(&source, "main", &target) {
                    Ok(result) => {
                        let out_path = output.unwrap_or_else(|| {
                            let mut p = input.clone();
                            p.set_extension("c");
                            p
                        });
                        fs::write(&out_path, &result.c_code).unwrap();
                        println!(
                            "✓ emitted C to {} ({} bytes)",
                            out_path.display(),
                            out_path.metadata().map(|m| m.len()).unwrap_or(0),
                        );
                    }
                    Err(errors) => {
                        for err in &errors {
                            eprintln!("error: {}", err);
                        }
                        process::exit(1);
                    }
                }
            } else {
                match ghc::compile_full(&source, "main", &target) {
                    Ok(result) => {
                        let name = input.file_stem().unwrap_or_default().to_string_lossy();
                        let out_dir = output
                            .clone()
                            .and_then(|p| {
                                if p.is_dir() {
                                    Some(p)
                                } else {
                                    p.parent().map(|x| x.to_path_buf())
                                }
                            })
                            .unwrap_or_else(|| {
                                let mut p = input.clone();
                                p.pop();
                                p.join("build")
                            });
                        fs::create_dir_all(&out_dir).unwrap();

                        let out_path = output.filter(|p| !p.is_dir());

                        match ghc::compile_to_binary(
                            &result.ir_module,
                            &target,
                            &name,
                            &out_dir,
                            opt,
                        ) {
                            Ok(cr) => {
                                let bin_size =
                                    fs::metadata(&cr.bin_path).map(|m| m.len()).unwrap_or(0);
                                let elf_size =
                                    fs::metadata(&cr.elf_path).map(|m| m.len()).unwrap_or(0);

                                if let Some(out) = out_path {
                                    // A requested name can already be the linker's output.
                                    if out.canonicalize().ok() != cr.bin_path.canonicalize().ok() {
                                        if let Err(err) = fs::copy(&cr.bin_path, &out) {
                                            eprintln!("cannot write {}: {err}", out.display());
                                            process::exit(1);
                                        }
                                    }
                                    println!(
                                        "✓ built {} ({}, {} bytes)",
                                        out.display(),
                                        result.target,
                                        bin_size
                                    );
                                } else {
                                    println!(
                                        "✓ built {} ({}, {} bytes, ELF: {} bytes)",
                                        cr.bin_path.display(),
                                        result.target,
                                        bin_size,
                                        elf_size
                                    );
                                }
                            }
                            Err(errors) => {
                                for err in &errors {
                                    eprintln!("error: {}", err);
                                }
                                process::exit(1);
                            }
                        }
                    }
                    Err(errors) => {
                        for err in &errors {
                            eprintln!("error: {}", err);
                        }
                        process::exit(1);
                    }
                }
            }
        }
        Command::New { name } => {
            let dir = PathBuf::from(&name);
            if dir.exists() {
                eprintln!("error: directory '{}' already exists", name);
                process::exit(1);
            }
            fs::create_dir_all(dir.join("src")).unwrap();
            fs::write(
                dir.join("src").join("main.ghost"),
                include_str!("../templates/main.ghost"),
            )
            .unwrap();
            println!("✓ created project '{}'", name);
        }
        Command::Flash {
            input,
            target,
            port,
        } => {
            if !input.exists() {
                eprintln!("error: binary '{}' not found", input.display());
                process::exit(1);
            }
            match target.as_str() {
                "stm32f411" | "stm32f4" => {
                    let cfg = port.as_deref().unwrap_or("/dev/ttyACM0");
                    println!(
                        "flashing {} to STM32F411 via OpenOCD (port: {})",
                        input.display(),
                        cfg
                    );

                    let mut cmd = process::Command::new("openocd");
                    cmd.args([
                        "-f",
                        "interface/stlink.cfg",
                        "-f",
                        "target/stm32f4x.cfg",
                        "-c",
                        &format!("program {} verify reset exit", input.display()),
                    ]);

                    match cmd.output() {
                        Ok(out) => {
                            if out.status.success() {
                                println!("✓ flash complete");
                            } else {
                                eprintln!(
                                    "openocd failed:\n{}",
                                    String::from_utf8_lossy(&out.stderr)
                                );
                                process::exit(1);
                            }
                        }
                        Err(e) => {
                            eprintln!("failed to run openocd: {} (is it installed?)", e);
                            eprintln!();
                            eprintln!("  install:  sudo pacman -S openocd");
                            eprintln!("  or flash manually:");
                            eprintln!(
                                "    openocd -f interface/stlink.cfg -f target/stm32f4x.cfg \\"
                            );
                            eprintln!("      -c \"program {} verify reset exit\"", input.display());
                            process::exit(1);
                        }
                    }
                }
                "esp32s3" => {
                    println!("flashing {} to ESP32-S3 via esptool", input.display());

                    let mut cmd = process::Command::new("esptool.py");
                    cmd.args(["--chip", "esp32s3", "write_flash", "-z", "0x0"]);
                    cmd.arg(&input);

                    match cmd.output() {
                        Ok(out) => {
                            if out.status.success() {
                                println!("✓ flash complete");
                            } else {
                                eprintln!(
                                    "esptool failed:\n{}",
                                    String::from_utf8_lossy(&out.stderr)
                                );
                                process::exit(1);
                            }
                        }
                        Err(e) => {
                            eprintln!("failed to run esptool.py: {} (is it installed?)", e);
                            eprintln!();
                            eprintln!("  install:  pip install esptool");
                            eprintln!("  or flash manually:");
                            eprintln!(
                                "    esptool.py --chip esp32s3 write_flash -z 0x0 {}",
                                input.display()
                            );
                            process::exit(1);
                        }
                    }
                }
                "esp32" => {
                    println!("flashing {} to ESP32 via esptool", input.display());

                    let mut cmd = process::Command::new("esptool.py");
                    cmd.args(["--chip", "esp32", "write_flash", "-z", "0x0"]);
                    cmd.arg(&input);

                    match cmd.output() {
                        Ok(out) => {
                            if out.status.success() {
                                println!("✓ flash complete");
                            } else {
                                eprintln!(
                                    "esptool failed:\n{}",
                                    String::from_utf8_lossy(&out.stderr)
                                );
                                process::exit(1);
                            }
                        }
                        Err(e) => {
                            eprintln!("failed to run esptool.py: {} (is it installed?)", e);
                            eprintln!();
                            eprintln!("  install:  pip install esptool");
                            eprintln!("  or flash manually:");
                            eprintln!(
                                "    esptool.py --chip esp32 write_flash -z 0x0 {}",
                                input.display()
                            );
                            process::exit(1);
                        }
                    }
                }
                "esp32c3" => {
                    println!("flashing {} to ESP32-C3 via esptool", input.display());

                    let mut cmd = process::Command::new("esptool.py");
                    cmd.args(["--chip", "esp32c3", "write_flash", "-z", "0x0"]);
                    cmd.arg(&input);

                    match cmd.output() {
                        Ok(out) => {
                            if out.status.success() {
                                println!("✓ flash complete");
                            } else {
                                eprintln!(
                                    "esptool failed:\n{}",
                                    String::from_utf8_lossy(&out.stderr)
                                );
                                process::exit(1);
                            }
                        }
                        Err(e) => {
                            eprintln!("failed to run esptool.py: {} (is it installed?)", e);
                            eprintln!();
                            eprintln!("  install:  pip install esptool");
                            eprintln!("  or flash manually:");
                            eprintln!(
                                "    esptool.py --chip esp32c3 write_flash -z 0x0 {}",
                                input.display()
                            );
                            process::exit(1);
                        }
                    }
                }
                _ => {
                    eprintln!("error: unsupported target '{}' for flashing", target);
                    process::exit(1);
                }
            }
        }
        Command::Tokens { input } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            ghc::dump_tokens(&source);
        }
        Command::Ast { input } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            match ghc::compile(&source) {
                Ok(program) => {
                    println!("{:#?}", program);
                }
                Err(errors) => {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    process::exit(1);
                }
            }
        }
        Command::Ir { input, target } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            match ghc::compile_full(&source, "main", &target) {
                Ok(result) => {
                    println!("{:#?}", result.ir_module);
                }
                Err(errors) => {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    process::exit(1);
                }
            }
        }
        Command::Llvm { input, target } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            match ghc::compile_full(&source, "main", &target) {
                Ok(result) => {
                    println!("{}", result.llvm_ir);
                }
                Err(errors) => {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    process::exit(1);
                }
            }
        }
        Command::C { input } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            match ghc::compile_full(&source, "main", "stm32f411") {
                Ok(result) => {
                    print!("{}", result.c_code);
                }
                Err(errors) => {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    process::exit(1);
                }
            }
        }
        Command::Run {
            input,
            entry,
            verbose,
        } => {
            let source = match fs::read_to_string(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {}: {}", input.display(), e);
                    process::exit(1);
                }
            };
            match ghc::run(&source, &entry, verbose) {
                Ok(result) => {
                    println!();
                    println!("━━━ Run complete ━━━");
                    println!("plasticity steps: {}", result.plasticity_steps);
                    println!("globals:");
                    let mut names: Vec<&String> = result.globals.keys().collect();
                    names.sort();
                    for name in names {
                        if let Some(val) = result.globals.get(name) {
                            println!("  {} = {}", name, val.to_display());
                        }
                    }
                }
                Err(errors) => {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    process::exit(1);
                }
            }
        }
    }
}
