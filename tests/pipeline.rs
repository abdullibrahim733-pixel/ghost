use ghc::{compile_full, run};
use std::{fs, process::Command};

const LEARN: &str = include_str!("../templates/main.ghost");
const EDGE: &str = include_str!("../examples/edge_ai.ghost");

#[test]
fn all_examples_pass_the_front_end() {
    for file in fs::read_dir("examples").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "ghost") {
            let src = fs::read_to_string(&path).unwrap();
            compile_full(&src, "main", "esp32s3")
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        }
    }
}

#[test]
fn scaffold_runs_without_hardware() {
    assert_eq!(run(LEARN, "main", false).unwrap().plasticity_steps, 2);
    assert!(run(LEARN, "missing", false).is_err());
}

#[test]
fn printing_preserves_utf8_and_other_builtins_still_check_arity() {
    let src = "async task main()\n    print(\"→\", 1)\n    println()\n";
    assert!(compile_full(src, "main", "stm32f411")
        .unwrap()
        .llvm_ir
        .contains(r"\e2\86\92"));
    assert!(run("async task main()\n    gpio_write(5)\n", "main", false).is_err());
}

#[test]
fn only_positive_fixed_tensor_sizes_are_accepted() {
    for size in ["0", "-1", "1.5", "32769", "random_int(8)"] {
        let src = format!("async task main()\n    let w = tensor({size})\n");
        assert!(compile_full(&src, "main", "stm32f411").is_err(), "{size}");
    }
}

#[test]
fn loop_control_and_weight_initialization_agree() {
    let src = r#"async task main()
    let w = tensor(3)
    changeable i = 0
    loop
        i = i + 1
        if i == 1
            continue
        if i == 4
            break
        reward w by 0.5
"#;
    assert_eq!(run(src, "main", false).unwrap().plasticity_steps, 2);
    let output = compile_full(src, "main", "stm32f411").unwrap();
    assert!(output.c_code.contains("float w[3] = {0};"));
    assert!(output.llvm_ir.contains("store [3 x float] zeroinitializer"));
    assert!(output.llvm_ir.contains("br label %loop_0.end"));
    assert_eq!(output.llvm_ir.matches("br label %loop_0.header").count(), 3);
    assert!(!output.llvm_ir.contains("br label %loop_0.end\n  br"));
}

#[test]
fn targets_are_explicit_and_loop_locals_have_a_fixed_stack_slot() {
    for (target, triple) in [
        ("stm32f411", "thumbv7em-none-eabi"),
        ("esp32c3", "riscv32-unknown-none-elf"),
        ("esp32", "xtensa-esp32-none-elf"),
        ("esp32s3", "xtensa-esp32s3-none-elf"),
    ] {
        let out = compile_full(EDGE, "main", target).unwrap();
        assert_eq!(out.target, triple);
        assert!(out
            .llvm_ir
            .split_once("loop_0.body:")
            .unwrap()
            .0
            .contains("%sensor = alloca"));
        assert!(out.llvm_ir.contains("@ghost_wait_ms(i32 200)"));
    }
    assert!(compile_full(EDGE, "main", "typo").is_err());
    assert!(compile_full(EDGE, "main", "esp32c6").is_err());
}

#[test]
fn cli_runs_sensor_demo_and_reports_all_learning_steps() {
    let output = Command::new(env!("CARGO_BIN_EXE_ghc"))
        .args(["run", "examples/edge_ai.ghost"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Learning complete!"));
    assert_eq!(stdout.matches("→").count(), 5);
    assert!(stdout.contains("plasticity steps: 10"));
}

#[test]
fn vm_matches_the_embedded_learning_fixture() {
    let output = Command::new(env!("CARGO_BIN_EXE_ghc"))
        .args(["run", "tests/learning.ghost", "--entry", "train"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("[0.25, 0.25, 0.25]"));
    assert!(stdout.contains("[0.0, 0.01, 0.02]"));
    assert!(stdout.contains("plasticity steps: 3"));
}

#[test]
fn less_than_compares_and_comments_may_sit_anywhere_in_a_block() {
    let src = r#"async task main()
    let w = tensor(3)
    changeable i = 0
    loop

        # a comment after a blank line
        if i < 3
            # a comment opening a block
            reward w by 0.5
        else
            break
        i = i + 1
"#;
    assert_eq!(run(src, "main", false).unwrap().plasticity_steps, 3);
}

#[test]
fn console_output_uses_the_type_of_each_argument() {
    let src = "async task main()\n    println(\"n=\", 7, 0.5)\n";
    let out = compile_full(src, "main", "stm32f411").unwrap();
    for call in [
        "ghost_print_str(ptr ",
        "ghost_print_int(i32 7)",
        "ghost_print_float(float ",
    ] {
        assert!(out.llvm_ir.contains(call), "{call}");
    }
    assert!(out
        .c_code
        .contains("ghost_print(7), ghost_print(0.5f), println()"));
}

#[test]
fn ghost_program_learns_raw_signals_from_reward() {
    for _ in 0..5 {
        let output = Command::new(env!("CARGO_BIN_EXE_ghc"))
            .args(["run", "examples/brain_selftest.ghost"])
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("GHOST TEST PASS"), "{stdout}");
    }
}

#[test]
fn brain_rejects_misuse() {
    let path = std::env::temp_dir().join(format!("ghost-misuse-{}.ghost", std::process::id()));
    fs::write(
        &path,
        r#"async task main()
    println(brain_act(), " ", brain_init(48, 2), " ", brain_init(8, 99), " ", brain_sample(1))
    println(brain_init(8, 2), " ", brain_act(), " ", brain_sample(99999), " ", brain_reward(101), " ", brain_reward(50))
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ghc"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    fs::remove_file(&path).unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("-2 -1 -1 -2\n0 -2 -3 -3 -2\n"), "{stdout}");
}

#[test]
fn llvm_backend_keeps_signs_and_uses_float_instructions() {
    let src = r#"async task main()
    brain_reward(-100)
    let x = 0.5
    let y = -x * 2.0
    if y < -0.5
        println(y)
"#;
    let out = compile_full(src, "main", "stm32f411").unwrap();
    for text in [
        "sub i32 0, 100",
        "fneg float",
        "fmul float",
        "fcmp olt float",
    ] {
        assert!(out.llvm_ir.contains(text), "{text}\n{}", out.llvm_ir);
    }
    assert!(out.c_code.contains("float y = "), "{}", out.c_code);
}

#[test]
fn each_run_starts_without_a_learner() {
    let train = r#"async task main()
    brain_init(8, 2)
    changeable full = 0
    loop
        if full == 1
            break
        full = brain_sample(5)
"#;
    let act = r#"async task main()
    let w = tensor(3)
    if brain_act() == -2
        reward w by 1.0
"#;
    run(train, "main", false).unwrap();
    assert_eq!(run(act, "main", false).unwrap().plasticity_steps, 1);
}

#[test]
fn creating_a_second_vm_keeps_the_first_learner() {
    let src = r#"async task train()
    brain_init(8, 2)
    changeable full = 0
    loop
        if full == 1
            break
        full = brain_sample(5)

async task decide()
    let w = tensor(3)
    if brain_act() >= 0
        reward w by 1.0
"#;
    let module = compile_full(src, "train", "stm32f411").unwrap().ir_module;
    let mut first = ghc::vm::Vm::new();
    first.load_module(&module);
    first.run("train");
    let mut second = ghc::vm::Vm::new();
    second.load_module(&module);
    second.run("decide");
    first.run("decide");
    assert_eq!(second.get_plasticity_step(), 0);
    assert_eq!(first.get_plasticity_step(), 1);
}

fn front_end_errors(src: &str) -> String {
    match compile_full(src, "main", "esp32s3") {
        Ok(_) => String::new(),
        Err(errors) => errors.join("\n"),
    }
}

#[test]
fn tasks_cannot_replace_built_in_functions() {
    for name in ["brain_act", "millis"] {
        let src =
            format!("async task {name}()\n    println(1)\n\nasync task main()\n    {name}()\n");
        assert!(front_end_errors(&src).contains("is a built-in function"));
    }
}

#[test]
fn tensor_uses_the_boards_cannot_run_are_rejected() {
    for line in [
        "println(tensor(3))",
        "let b = a",
        "a = 5",
        "let b = a + 1",
        "brain_sample(a)",
    ] {
        let src = format!("async task main()\n    let a = tensor(3)\n    {line}\n");
        assert!(front_end_errors(&src).contains("tensor"), "{line}");
    }
    // A number that reuses the name is fine, and only inside its block.
    let src = "async task main()\n    let a = tensor(3)\n    loop\n        let a = 1\n        let b = a + 1\n        break\n";
    assert_eq!(front_end_errors(src), "");
    assert!(front_end_errors(&format!("{src}    let c = a\n")).contains("tensor 'a'"));
}
