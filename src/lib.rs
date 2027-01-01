pub mod ast;
pub mod codegen;
pub mod ir;
pub mod ir_builder;
pub mod parser;
pub mod plasticity;
pub mod tokenizer;
pub mod typecheck;
pub mod vm;

use ast::Program;
use codegen::compile::CompileResult;
use codegen::Target;
use ir::IrModule;
use vm::Vm;

/// Compile a Ghost source file. Returns the parsed AST.
pub fn compile(source: &str) -> Result<Program, Vec<String>> {
    parser::Parser::parse(source)
}

/// Full compilation pipeline: parse → typecheck → lower → codegen
pub fn compile_full(
    source: &str,
    _name: &str,
    target: &str,
) -> Result<PipelineResult, Vec<String>> {
    let program = parser::Parser::parse(source)?;

    let mut tc = typecheck::TypeChecker::new();
    let symbols = tc.check(&program)?;

    let mut builder = ir_builder::IrBuilder::new(symbols);
    let ir_module = builder.lower(&program);

    let target =
        Target::from_str(target).ok_or_else(|| vec![format!("unknown target '{target}'")])?;

    let llvm_ir = codegen::emit_llvm(&ir_module, &target);
    let c_code = codegen::emit_c(&ir_module);

    Ok(PipelineResult {
        program,
        ir_module,
        llvm_ir,
        c_code,
        target: target.llvm_triple().to_string(),
    })
}

pub struct PipelineResult {
    pub program: Program,
    pub ir_module: IrModule,
    pub llvm_ir: String,
    pub c_code: String,
    pub target: String,
}

/// Parse, type-check, lower, and run a Ghost program in the VM
pub fn run(source: &str, entry: &str, verbose: bool) -> Result<RunResult, Vec<String>> {
    let program = parser::Parser::parse(source)?;

    let mut tc = typecheck::TypeChecker::new();
    let symbols = tc.check(&program)?;

    let mut builder = ir_builder::IrBuilder::new(symbols);
    let ir_module = builder.lower(&program);

    if !ir_module.functions.iter().any(|f| f.name == entry) {
        return Err(vec![format!("entry point '{entry}' not found")]);
    }
    vm::set_verbose(verbose);
    let mut vm = Vm::new();
    vm.load_module(&ir_module);

    vm.run(entry);

    Ok(RunResult {
        globals: vm.get_globals().clone(),
        plasticity_steps: vm.get_plasticity_step(),
    })
}

pub struct RunResult {
    pub globals: std::collections::HashMap<String, vm::Value>,
    pub plasticity_steps: usize,
}

/// Compile a Ghost IR module to an embedded binary
pub fn compile_to_binary(
    ir_module: &IrModule,
    target: &str,
    name: &str,
    out_dir: &std::path::Path,
    opt_level: u8,
) -> Result<CompileResult, Vec<String>> {
    let target =
        Target::from_str(target).ok_or_else(|| vec![format!("unknown target '{target}'")])?;
    codegen::compile::compile_to_binary(ir_module, &target, name, out_dir, opt_level)
        .map_err(|e| vec![e])
}

/// Pretty-print a token stream for debugging
pub fn dump_tokens(source: &str) {
    let tokens = tokenizer::tokenize(source);
    for tok in &tokens {
        eprintln!("{:>4}:{:<4}  {}", tok.span.line, tok.span.col, tok.kind);
    }
}
