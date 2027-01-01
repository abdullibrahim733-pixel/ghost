use super::memory_region_section;
use crate::ast::MemoryRegion;
use crate::ir::*;
use std::collections::HashMap;

pub fn emit(module: &IrModule) -> String {
    let mut emitter = CBackend::new();
    emitter.emit_module(module)
}

struct CBackend {
    tensor_sizes: HashMap<String, usize>,
}

impl CBackend {
    fn new() -> Self {
        CBackend {
            tensor_sizes: HashMap::new(),
        }
    }

    fn emit_module(&mut self, module: &IrModule) -> String {
        let mut out = String::new();

        out.push_str("/* Ghost compiler v0.1 - C Backend */\n");
        out.push_str("#include <stdint.h>\n");
        out.push_str("#include <stdbool.h>\n");
        // Embedded targets link against the runtime HAL (ghost_rt.c). Include
        // its prototypes so builtin calls are properly declared.
        out.push_str("#include \"ghost_rt.h\"\n\n");

        for st in &module.struct_types {
            self.emit_struct_type(&mut out, st);
        }

        for g in &module.globals {
            self.emit_global(&mut out, g);
        }

        for f in &module.functions {
            self.emit_function(&mut out, f);
        }

        out
    }

    fn emit_struct_type(&self, out: &mut String, st: &IrStructType) {
        out.push_str(&format!("typedef struct {{\n"));
        for f in &st.fields {
            out.push_str(&format!("    {} {};\n", ir_type_to_c(&f.typ), f.name));
        }
        out.push_str(&format!("}} {};\n\n", st.name));
    }

    fn emit_global(&self, out: &mut String, g: &IrGlobal) {
        let ct = ir_type_to_c(&g.typ);
        let section = memory_region_section(&g.memory_region);
        if g.is_constant {
            out.push_str("static const ");
        }
        out.push_str(&format!(
            "__attribute__((section(\"{}\"))) {} {}",
            section, ct, g.name
        ));
        if let Some(ref init) = g.init {
            out.push_str(" = ");
            out.push_str(&ir_expr_to_c(init));
        } else {
            out.push_str(" = {0}");
        }
        out.push_str(";\n\n");
    }

    fn emit_function(&mut self, out: &mut String, f: &IrFunction) {
        let ret_c = ir_type_to_c(&f.return_type);
        out.push_str(&format!("{} {}(", ret_c, f.name));
        let param_strs: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{} {}", ir_type_to_c(&p.typ), p.name))
            .collect();
        out.push_str(&param_strs.join(", "));
        out.push_str(") {\n");

        self.tensor_sizes.clear();
        for stmt in &f.body {
            self.emit_stmt(out, stmt, 1);
        }

        out.push_str("    return;\n");
        out.push_str("}\n");
    }

    /// Console call for one `print` argument. C arrays do not carry their
    /// length, so tensors need it from here.
    fn print_arg(&self, arg: &IrExpr) -> String {
        if let IrExpr::Var(name, _) = arg {
            if let Some(n) = self.tensor_sizes.get(name) {
                return format!("ghost_print_tensor({name}, {n})");
            }
        }
        format!("ghost_print({})", ir_expr_to_c(arg))
    }

    fn emit_stmt(&mut self, out: &mut String, stmt: &IrStmt, indent: usize) {
        let ind = "    ".repeat(indent);
        match stmt {
            IrStmt::VarDecl(name, typ, init, _mutable, _plastic, region) => {
                if *region != MemoryRegion::None {
                    let section = memory_region_section(region);
                    let ct = ir_type_to_c(typ);
                    out.push_str(&format!(
                        "{}__attribute__((section(\"{}\"))) {} {} = {{0}};\n",
                        ind, section, ct, name
                    ));
                    if let Some(init_expr) = init {
                        let val = ir_expr_to_c(init_expr);
                        out.push_str(&format!("{} = {};\n", ind, val));
                    }
                    return;
                }
                if let Some(IrExpr::Call(fn_name, args, _)) = init {
                    if fn_name == "tensor" && !args.is_empty() {
                        if let IrExpr::ConstInt(n, _) = &args[0] {
                            let n = *n as usize;
                            self.tensor_sizes.insert(name.clone(), n);
                            out.push_str(&format!("{}float {}[{}] = {{0}};\n", ind, name, n));
                            return;
                        }
                    }
                }
                let ct = ir_type_to_c(typ);
                out.push_str(&format!("{}{} {}", ind, ct, name));
                if let Some(init_expr) = init {
                    out.push_str(&format!(" = {}", ir_expr_to_c(init_expr)));
                }
                out.push_str(";\n");
            }
            IrStmt::Assign(target, value) => {
                out.push_str(&format!(
                    "{}{} = {};\n",
                    ind,
                    ir_expr_to_c(target),
                    ir_expr_to_c(value)
                ));
            }
            IrStmt::Expr(expr) => {
                if let IrExpr::MethodCall(receiver, method, _args, _) = expr {
                    if method == "show" || method == "print" {
                        if let IrExpr::Var(name, _) = receiver.as_ref() {
                            let len = self.tensor_sizes.get(name).copied().unwrap_or(0);
                            out.push_str(&format!(
                                "{}ghost_tensor_show({}, {});\n",
                                ind, name, len
                            ));
                            return;
                        }
                    }
                }
                let e = match expr {
                    IrExpr::Call(name, args, _)
                        if matches!(name.as_str(), "print" | "println") && !args.is_empty() =>
                    {
                        let parts: Vec<String> = args.iter().map(|a| self.print_arg(a)).collect();
                        format!("({}, {name}())", parts.join(", "))
                    }
                    _ => ir_expr_to_c(expr),
                };
                if !e.is_empty() {
                    out.push_str(&format!("{}{};\n", ind, e));
                }
            }
            IrStmt::If(cond, then_body, else_body) => {
                let c = ir_expr_to_c(cond);
                out.push_str(&format!("{}if ({}) {{\n", ind, c));
                for s in then_body {
                    self.emit_stmt(out, s, indent + 1);
                }
                if !else_body.is_empty() {
                    out.push_str(&format!("{}}} else {{\n", ind));
                    for s in else_body {
                        self.emit_stmt(out, s, indent + 1);
                    }
                }
                out.push_str(&format!("{}}}\n", ind));
            }
            IrStmt::Loop(label, body) => {
                out.push_str(&format!("{}for (;;) {{\n", ind));
                out.push_str(&format!("{}  /* loop {} */\n", ind, label));
                for s in body {
                    self.emit_stmt(out, s, indent + 1);
                }
                out.push_str(&format!("{}}}\n", ind));
            }
            IrStmt::Return(Some(val)) => {
                let v = ir_expr_to_c(val);
                out.push_str(&format!("{}return {};\n", ind, v));
            }
            IrStmt::Return(None) => {
                out.push_str(&format!("{}return;\n", ind));
            }
            IrStmt::Wait(duration, _) => {
                out.push_str(&format!("{}ghost_wait_ms({});\n", ind, duration));
            }
            IrStmt::Reward(target, _, amount) => {
                let (name, len) = self.tensor_target(target);
                let a = ir_expr_to_c(amount);
                out.push_str(&format!("{}ghost_reward({}, {}, {});\n", ind, name, len, a));
            }
            IrStmt::Punish(target, _, amount) => {
                let (name, len) = self.tensor_target(target);
                let a = ir_expr_to_c(amount);
                out.push_str(&format!("{}ghost_punish({}, {}, {});\n", ind, name, len, a));
            }
            IrStmt::MutateLifecycle(target, threshold) => {
                let (name, len) = self.tensor_target(target);
                let th = ir_expr_to_c(threshold);
                out.push_str(&format!(
                    "{}ghost_mutate_lifecycle({}, {}, {});\n",
                    ind, name, len, th
                ));
            }
            IrStmt::Run(name, args) => {
                let arg_strs: Vec<String> = args.iter().map(|a| ir_expr_to_c(a)).collect();
                out.push_str(&format!("{}{}({});\n", ind, name, arg_strs.join(", ")));
            }
            IrStmt::Block(stmts) => {
                for s in stmts {
                    self.emit_stmt(out, s, indent);
                }
            }
            IrStmt::Break(_) => {
                out.push_str(&format!("{}break;\n", ind));
            }
            IrStmt::Continue(_) => {
                out.push_str(&format!("{}continue;\n", ind));
            }
            IrStmt::Nop => {}
        }
    }

    fn tensor_target(&self, target: &IrExpr) -> (String, usize) {
        match target {
            IrExpr::Var(name, _) => {
                let len = self.tensor_sizes.get(name).copied().unwrap_or(0);
                (name.clone(), len)
            }
            _ => (ir_expr_to_c(target), 0),
        }
    }
}

fn ir_type_to_c(typ: &IrType) -> String {
    match typ {
        IrType::Void => "void".to_string(),
        IrType::Bool => "bool".to_string(),
        IrType::I8 => "int8_t".to_string(),
        IrType::I16 => "int16_t".to_string(),
        IrType::I32 => "int32_t".to_string(),
        IrType::I64 => "int64_t".to_string(),
        IrType::U8 => "uint8_t".to_string(),
        IrType::U16 => "uint16_t".to_string(),
        IrType::U32 => "uint32_t".to_string(),
        IrType::U64 => "uint64_t".to_string(),
        IrType::F32 => "float".to_string(),
        IrType::F64 => "double".to_string(),
        IrType::Pointer(inner) | IrType::MutPointer(inner) => format!("{}*", ir_type_to_c(inner)),
        IrType::Array(elem, n) => format!("{}[{}]", ir_type_to_c(elem), n),
        IrType::Struct(name) => name.to_string(),
        IrType::Tensor(elem, _dims) => format!("{}*", ir_type_to_c(elem)),
        IrType::Named(s) => s.clone(),
        IrType::Str => "const char*".to_string(),
        IrType::Infer => "int32_t".to_string(),
    }
}

fn ir_expr_to_c(expr: &IrExpr) -> String {
    match expr {
        IrExpr::ConstInt(n, _) => n.to_string(),
        IrExpr::ConstFloat(n, _) => {
            if n.is_infinite() {
                if *n > 0.0 {
                    "INFINITY".to_string()
                } else {
                    "-INFINITY".to_string()
                }
            } else if n.is_nan() {
                "NAN".to_string()
            } else {
                format!("{:?}f", n)
            }
        }
        IrExpr::ConstBool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        IrExpr::ConstString(s) => format!(
            "\"{}\"",
            s.as_bytes()
                .iter()
                .map(|b| match b {
                    b' '..=b'~' if !matches!(b, b'"' | b'\\') => (*b as char).to_string(),
                    _ => format!("\\{:03o}", b),
                })
                .collect::<String>()
        ),
        IrExpr::Var(name, _) => name.clone(),
        IrExpr::Binary(op, left, right, _) => {
            let l = ir_expr_to_c(left);
            let r = ir_expr_to_c(right);
            match op {
                IrBinOp::Add => format!("({} + {})", l, r),
                IrBinOp::Sub => format!("({} - {})", l, r),
                IrBinOp::Mul => format!("({} * {})", l, r),
                IrBinOp::Div => format!("({} / {})", l, r),
                IrBinOp::Mod => format!("({} % {})", l, r),
                IrBinOp::Eq => format!("({} == {})", l, r),
                IrBinOp::Ne => format!("({} != {})", l, r),
                IrBinOp::Lt => format!("({} < {})", l, r),
                IrBinOp::Le => format!("({} <= {})", l, r),
                IrBinOp::Gt => format!("({} > {})", l, r),
                IrBinOp::Ge => format!("({} >= {})", l, r),
                IrBinOp::And => format!("({} && {})", l, r),
                IrBinOp::Or => format!("({} || {})", l, r),
                IrBinOp::BitAnd => format!("({} & {})", l, r),
                IrBinOp::BitOr => format!("({} | {})", l, r),
                IrBinOp::BitXor => format!("({} ^ {})", l, r),
                IrBinOp::Shl => format!("({} << {})", l, r),
                IrBinOp::Shr => format!("({} >> {})", l, r),
            }
        }
        IrExpr::Unary(op, expr, _) => {
            let e = ir_expr_to_c(expr);
            match op {
                IrUnOp::Neg => format!("(-{})", e),
                IrUnOp::Not => format!("(!{})", e),
                IrUnOp::BitNot => format!("(~{})", e),
            }
        }
        IrExpr::Field(recv, field, _) => {
            format!("{}.{}", ir_expr_to_c(recv), field)
        }
        IrExpr::Index(target, indices, _) => {
            let idx_strs: Vec<String> = indices.iter().map(|i| ir_expr_to_c(i)).collect();
            format!("{}[{}]", ir_expr_to_c(target), idx_strs.join("]["))
        }
        IrExpr::Call(name, args, _) => {
            let arg_strs: Vec<String> = args.iter().map(|a| ir_expr_to_c(a)).collect();
            // Each argument goes to the console function for its type.
            if matches!(name.as_str(), "print" | "println") && !args.is_empty() {
                let effects = arg_strs
                    .iter()
                    .map(|a| format!("ghost_print({a})"))
                    .collect::<Vec<_>>();
                return format!("({}, {}())", effects.join(", "), name);
            }
            format!("{}({})", name, arg_strs.join(", "))
        }
        IrExpr::MethodCall(recv, method, args, _) => {
            let arg_strs: Vec<String> = args.iter().map(|a| ir_expr_to_c(a)).collect();
            format!("{}.{}({})", ir_expr_to_c(recv), method, arg_strs.join(", "))
        }
        IrExpr::Borrow(expr, _) => format!("(&{})", ir_expr_to_c(expr)),
        IrExpr::Deref(expr) => format!("(*{})", ir_expr_to_c(expr)),
        IrExpr::Cast(expr, _) => ir_expr_to_c(expr),
        IrExpr::Load(ptr) => format!("(*{})", ir_expr_to_c(ptr)),
        IrExpr::AddrOf(expr) => format!("(&{})", ir_expr_to_c(expr)),
        IrExpr::TensorInit(vals, _) => {
            let v: Vec<String> = vals.iter().map(|v| ir_expr_to_c(v)).collect();
            format!("{{{}}}", v.join(", "))
        }
        IrExpr::StructInit(name, fields, _) => {
            let f: Vec<String> = fields
                .iter()
                .map(|(n, e)| format!(".{} = {}", n, ir_expr_to_c(e)))
                .collect();
            format!("({}){{{}}}", name, f.join(", "))
        }
        IrExpr::SizeOf(typ) => format!("sizeof({})", ir_type_to_c(typ)),
        IrExpr::Match(disc, _) => ir_expr_to_c(disc),
    }
}
