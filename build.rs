//! Builds the on-device learning library for the host VM, so `ghc run` uses
//! the same C code as the boards. Needs a C compiler (`cc`, or set `CC`).
use std::{env, path::PathBuf, process::Command};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let cc = env::var("CC").unwrap_or_else(|_| "cc".into());
    let mut objects = Vec::new();
    for name in ["ghost_learn", "ghost_brain"] {
        let object = out.join(format!("{name}.o"));
        run(Command::new(&cc)
            .args(["-std=c11", "-O2", "-fPIC", "-c"])
            .arg("-DGHOST_BRAIN_STORAGE=_Thread_local")
            .arg(format!("runtime/learn/{name}.c"))
            .arg("-o")
            .arg(&object));
        objects.push(object);
    }
    let library = out.join("libghost_learn.a");
    let _ = std::fs::remove_file(&library);
    run(Command::new("ar").arg("crs").arg(&library).args(&objects));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ghost_learn");
    println!("cargo:rerun-if-changed=runtime/learn");
    println!("cargo:rerun-if-env-changed=CC");
}

fn run(command: &mut Command) {
    let status = command
        .status()
        .unwrap_or_else(|e| panic!("could not run {command:?}: {e}"));
    assert!(status.success(), "{command:?} failed");
}
