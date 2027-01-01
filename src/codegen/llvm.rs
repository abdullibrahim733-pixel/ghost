use super::{memory_region_section, Target};
use crate::ast::MemoryRegion;
use crate::ir::*;
use std::collections::HashMap;

pub struct LlvmEmitter {
    strings: Vec<String>,
    string_map: HashMap<String, usize>,
    tensor_sizes: HashMap<String, usize>,
    global_vars: HashMap<String, String>,
    allocations: String,
}

impl LlvmEmitter {
    pub fn new() -> Self {
        LlvmEmitter {
            strings: Vec::new(),
            string_map: HashMap::new(),
            tensor_sizes: HashMap::new(),
            global_vars: HashMap::new(),
            allocations: String::new(),
        }
    }

    fn register_string(&mut self, s: &str) -> usize {
        if let Some(&idx) = self.string_map.get(s) {
            return idx;
        }
        let idx = self.strings.len();
        self.strings.push(s.to_string());
        self.string_map.insert(s.to_string(), idx);
        idx
    }

    fn register_strings_in_module(&mut self, module: &IrModule) {
        for f in &module.functions {
            self.register_strings_in_stmts(&f.body);
        }
        for g in &module.globals {
            if let Some(ref init) = g.init {
                self.register_strings_in_expr(init);
            }
        }
    }

    fn register_strings_in_stmts(&mut self, stmts: &[IrStmt]) {
        for stmt in stmts {
            self.register_strings_in_stmt(stmt);
        }
    }

    fn register_strings_in_stmt(&mut self, stmt: &IrStmt) {
        match stmt {
            IrStmt::VarDecl(_, _, init, _, _, _) => {
                if let Some(e) = init {
                    self.register_strings_in_expr(e);
                }
            }
            IrStmt::Assign(target, value) => {
                self.register_strings_in_expr(target);
                self.register_strings_in_expr(value);
            }
            IrStmt::Expr(e) => self.register_strings_in_expr(e),
            IrStmt::If(cond, then_body, else_body) => {
                self.register_strings_in_expr(cond);
                self.register_strings_in_stmts(then_body);
                self.register_strings_in_stmts(else_body);
            }
            IrStmt::Loop(_, body) => self.register_strings_in_stmts(body),
            IrStmt::Return(Some(e)) => self.register_strings_in_expr(e),
            IrStmt::Block(stmts) => self.register_strings_in_stmts(stmts),
            IrStmt::Reward(target, activation, amount) => {
                self.register_strings_in_expr(target);
                self.register_strings_in_expr(activation);
                self.register_strings_in_expr(amount);
            }
            IrStmt::Punish(target, activation, amount) => {
                self.register_strings_in_expr(target);
                self.register_strings_in_expr(activation);
                self.register_strings_in_expr(amount);
            }
            IrStmt::MutateLifecycle(target, threshold) => {
                self.register_strings_in_expr(target);
                self.register_strings_in_expr(threshold);
            }
            IrStmt::Run(_, args) => {
                for a in args {
                    self.register_strings_in_expr(a);
                }
            }
            _ => {}
        }
    }

    fn register_strings_in_expr(&mut self, expr: &IrExpr) {
        match expr {
            IrExpr::ConstString(s) => {
                self.register_string(s);
            }
            IrExpr::Binary(_, left, right, _) => {
                self.register_strings_in_expr(left);
                self.register_strings_in_expr(right);
            }
            IrExpr::Unary(_, e, _) => self.register_strings_in_expr(e),
            IrExpr::Call(_, args, _) => {
                for a in args {
                    self.register_strings_in_expr(a);
                }
            }
            IrExpr::MethodCall(recv, _, args, _) => {
                self.register_strings_in_expr(recv);
                for a in args {
                    self.register_strings_in_expr(a);
                }
            }
            IrExpr::Field(recv, _, _) => self.register_strings_in_expr(recv),
            IrExpr::Index(target, indices, _) => {
                self.register_strings_in_expr(target);
                for i in indices {
                    self.register_strings_in_expr(i);
                }
            }
            IrExpr::Load(e) => self.register_strings_in_expr(e),
            IrExpr::AddrOf(e) => self.register_strings_in_expr(e),
            IrExpr::Borrow(e, _) => self.register_strings_in_expr(e),
            IrExpr::Deref(e) => self.register_strings_in_expr(e),
            IrExpr::Cast(e, _) => self.register_strings_in_expr(e),
            IrExpr::TensorInit(vals, _) => {
                for v in vals {
                    self.register_strings_in_expr(v);
                }
            }
            IrExpr::StructInit(_, fields, _) => {
                for (_, e) in fields {
                    self.register_strings_in_expr(e);
                }
            }
            _ => {}
        }
    }

    fn emit_string_globals(&self, out: &mut String) {
        for (i, s) in self.strings.iter().enumerate() {
            let len = s.len() + 1;
            out.push_str(&format!(
                "@.str.{} = private unnamed_addr constant [{} x i8] c\"",
                i, len
            ));
            for &b in s.as_bytes() {
                match b {
                    b'\\' => out.push_str("\\\\"),
                    b'"' => out.push_str("\\22"),
                    b'\n' => out.push_str("\\0a"),
                    b'\r' => out.push_str("\\0d"),
                    b'\t' => out.push_str("\\09"),
                    0x20..=0x7e => out.push(b as char),
                    _ => out.push_str(&format!("\\{:02x}", b)),
                }
            }
            out.push_str("\\00\"\n");
        }
        if !self.strings.is_empty() {
            out.push_str("\n");
        }
    }

    fn string_ref(&self, s: &str) -> String {
        match self.string_map.get(s) {
            Some(&idx) => format!("@.str.{}", idx),
            None => format!("@.str.{}", 0),
        }
    }

    fn emit_struct_type(&self, out: &mut String, st: &IrStructType) {
        out.push_str(&format!("%struct.{} = type {{ ", st.name));
        let field_types: Vec<String> = st
            .fields
            .iter()
            .map(|f| self.ir_type_to_llvm(&f.typ))
            .collect();
        out.push_str(&field_types.join(", "));
        out.push_str(" }\n\n");
    }

    fn emit_global(&mut self, out: &mut String, g: &IrGlobal) {
        let lt = self.ir_type_to_llvm(&g.typ);
        let section = memory_region_section(&g.memory_region);
        let storage = if g.is_constant { "constant" } else { "global" };
        self.global_vars.insert(g.name.clone(), g.name.clone());
        out.push_str(&format!("@{} = {} {} ", g.name, storage, lt));
        if let Some(ref init) = g.init {
            let mut var_count = 0;
            let mut tmp = String::new();
            let init_val = self.ir_expr_to_llvm(&mut tmp, &mut var_count, init);
            out.push_str(&tmp);
            out.push_str(&init_val);
        } else {
            out.push_str("zeroinitializer");
        }
        out.push_str(&format!(
            ", section \"{}\", align {}\n\n",
            section,
            g.typ.size_of().max(1)
        ));
    }

    fn emit_function(&mut self, out: &mut String, f: &IrFunction) {
        let ret_lt = self.ir_type_to_llvm(&f.return_type);
        out.push_str(&format!("define {} @{}(", ret_lt, f.name));
        let param_strs: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{} %{}.param", self.ir_type_to_llvm(&p.typ), p.name))
            .collect();
        out.push_str(&param_strs.join(", "));
        out.push_str(") nounwind {\n");

        let mut var_count = 0;

        for p in &f.params {
            let lt = self.ir_type_to_llvm(&p.typ);
            out.push_str(&format!(
                "  %{} = alloca {}, align {}\n",
                p.name,
                lt,
                p.typ.size_of().max(1)
            ));
            out.push_str(&format!(
                "  store {} %{}.param, ptr %{}\n",
                lt, p.name, p.name
            ));
        }

        // Allocate locals once per call, even for declarations inside loops.
        // Initialization still runs each time the declaration is reached.
        self.tensor_sizes.clear();
        self.allocations.clear();
        let mut body = String::new();
        let terminated = self.emit_block(&mut body, &f.body, &mut var_count);
        out.push_str(&self.allocations);
        out.push_str(&body);
        if ret_lt == "void" && !terminated {
            out.push_str("  ret void\n");
        }
        out.push_str("}\n\n");
    }

    /// True if the current basic block already has a terminator.
    fn emit_block(&mut self, out: &mut String, stmts: &[IrStmt], var_count: &mut usize) -> bool {
        for stmt in stmts {
            if let IrStmt::Block(nested) = stmt {
                if self.emit_block(out, nested, var_count) {
                    return true;
                }
                continue;
            }
            self.emit_stmt(out, stmt, var_count);
            if matches!(
                stmt,
                IrStmt::Return(_) | IrStmt::Break(Some(_)) | IrStmt::Continue(Some(_))
            ) {
                return true;
            }
        }
        false
    }

    fn emit_stmt(&mut self, out: &mut String, stmt: &IrStmt, var_count: &mut usize) {
        match stmt {
            IrStmt::VarDecl(name, typ, init, _mutable, _plastic, region) => {
                if *region != MemoryRegion::None {
                    let section = memory_region_section(region);
                    let lt = self.ir_type_to_llvm(typ);
                    let align = typ.size_of().max(1);
                    let global_name = format!("{}.local", name);
                    self.global_vars.insert(name.clone(), global_name.clone());
                    out.push_str(&format!(
                        "  @{} = private global {} zeroinitializer, section \"{}\", align {}\n",
                        global_name, lt, section, align
                    ));
                    if let Some(init_expr) = init {
                        let val = self.ir_expr_as(out, var_count, init_expr, &lt);
                        out.push_str(&format!("  store {} {}, ptr @{}\n", lt, val, global_name));
                    }
                    return;
                }
                if let Some(IrExpr::Call(fn_name, args, _)) = init {
                    if fn_name == "tensor" && !args.is_empty() {
                        if let IrExpr::ConstInt(n, _) = &args[0] {
                            let n = *n as usize;
                            self.tensor_sizes.insert(name.clone(), n);
                            self.allocations
                                .push_str(&format!("  %{name} = alloca [{n} x float], align 4\n"));
                            out.push_str(&format!(
                                "  store [{n} x float] zeroinitializer, ptr %{name}, align 4\n"
                            ));
                            return;
                        }
                    }
                }
                let lt = self.ir_type_to_llvm(typ);
                self.allocations.push_str(&format!(
                    "  %{} = alloca {}, align {}\n",
                    name,
                    lt,
                    typ.size_of().max(1)
                ));
                if let Some(init_expr) = init {
                    let val = self.ir_expr_as(out, var_count, init_expr, &lt);
                    out.push_str(&format!("  store {} {}, ptr %{}\n", lt, val, name));
                }
            }
            IrStmt::Assign(target, value) => {
                let lt = match target {
                    IrExpr::Var(..) => self.ir_expr_to_llvm_type(target),
                    _ => self.ir_expr_to_llvm_type(value),
                };
                let val = self.ir_expr_as(out, var_count, value, &lt);
                let target_addr = self.ir_expr_to_llvm_addr(out, var_count, target);
                out.push_str(&format!("  store {} {}, ptr {}\n", lt, val, target_addr));
            }
            IrStmt::Expr(expr) => {
                self.ir_expr_to_llvm(out, var_count, expr);
            }
            IrStmt::If(cond, then_body, else_body) => {
                let cond_val = self.ir_expr_to_llvm(out, var_count, cond);
                let then_label = format!("if.then.{}", *var_count);
                let else_label = format!("if.else.{}", *var_count);
                let end_label = format!("if.end.{}", *var_count);
                *var_count += 1;

                out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cond_val, then_label, else_label
                ));
                out.push_str(&format!("{}:\n", then_label));
                if !self.emit_block(out, then_body, var_count) {
                    out.push_str(&format!("  br label %{}\n", end_label));
                }
                out.push_str(&format!("{}:\n", else_label));
                if !self.emit_block(out, else_body, var_count) {
                    out.push_str(&format!("  br label %{}\n", end_label));
                }
                out.push_str(&format!("{}:\n", end_label));
            }
            IrStmt::Loop(label, body) => {
                let header = format!("{}.header", label);
                let body_label = format!("{}.body", label);
                let end_label = format!("{}.end", label);
                out.push_str(&format!("  br label %{}\n", header));
                out.push_str(&format!("{}:\n", header));
                out.push_str(&format!("  br label %{}\n", body_label));
                out.push_str(&format!("{}:\n", body_label));
                if !self.emit_block(out, body, var_count) {
                    out.push_str(&format!("  br label %{}\n", header));
                }
                out.push_str(&format!("{}:\n", end_label));
            }
            IrStmt::Return(Some(val)) => {
                let v = self.ir_expr_to_llvm(out, var_count, val);
                out.push_str(&format!("  ret {} {}\n", self.ir_expr_to_llvm_type(val), v));
            }
            IrStmt::Return(None) => {
                out.push_str("  ret void\n");
            }
            IrStmt::Wait(duration, _) => {
                out.push_str(&format!("  call void @ghost_wait_ms(i32 {})\n", duration));
            }
            IrStmt::Reward(target, _, amount) => {
                let (ptr, len) = self.tensor_target_addr(out, var_count, target);
                let a = self.ir_expr_to_llvm(out, var_count, amount);
                out.push_str(&format!(
                    "  call void @ghost_reward({}, i32 {}, float {})\n",
                    ptr, len, a
                ));
            }
            IrStmt::Punish(target, _, amount) => {
                let (ptr, len) = self.tensor_target_addr(out, var_count, target);
                let a = self.ir_expr_to_llvm(out, var_count, amount);
                out.push_str(&format!(
                    "  call void @ghost_punish({}, i32 {}, float {})\n",
                    ptr, len, a
                ));
            }
            IrStmt::MutateLifecycle(target, threshold) => {
                let (ptr, len) = self.tensor_target_addr(out, var_count, target);
                let th = self.ir_expr_to_llvm(out, var_count, threshold);
                out.push_str(&format!(
                    "  call void @ghost_mutate_lifecycle({}, i32 {}, float {})\n",
                    ptr, len, th
                ));
            }
            IrStmt::Run(name, args) => {
                let arg_strs: Vec<String> = args
                    .iter()
                    .map(|a| {
                        format!(
                            "{} {}",
                            self.ir_expr_to_llvm_type(a),
                            self.ir_expr_to_llvm(out, var_count, a)
                        )
                    })
                    .collect();
                out.push_str(&format!("  call void @{}({})\n", name, arg_strs.join(", ")));
            }
            IrStmt::Block(stmts) => {
                for s in stmts {
                    self.emit_stmt(out, s, var_count);
                }
            }
            IrStmt::Break(Some(label)) => out.push_str(&format!("  br label %{}.end\n", label)),
            IrStmt::Continue(Some(label)) => {
                out.push_str(&format!("  br label %{}.header\n", label))
            }
            IrStmt::Break(None) | IrStmt::Continue(None) | IrStmt::Nop => {}
        }
    }

    /// Evaluate `expr` and convert the result to the numeric type `to`.
    fn ir_expr_as(
        &mut self,
        out: &mut String,
        var_count: &mut usize,
        expr: &IrExpr,
        to: &str,
    ) -> String {
        let value = self.ir_expr_to_llvm(out, var_count, expr);
        // An integer literal has no type of its own in LLVM text.
        if matches!(expr, IrExpr::ConstInt(..)) {
            return value;
        }
        let from = self.ir_expr_to_llvm_type(expr);
        self.convert(out, var_count, &value, &from, to, is_unsigned(expr))
    }

    fn convert(
        &self,
        out: &mut String,
        var_count: &mut usize,
        value: &str,
        from: &str,
        to: &str,
        unsigned: bool,
    ) -> String {
        let bits = |t: &str| t.strip_prefix('i').and_then(|n| n.parse::<u32>().ok());
        let instruction = match (bits(from), bits(to)) {
            (Some(a), Some(b)) if a > b => "trunc",
            (Some(a), Some(b)) if a < b && unsigned => "zext",
            (Some(a), Some(b)) if a < b => "sext",
            _ if from == "float" && to == "double" => "fpext",
            _ if from == "double" && to == "float" => "fptrunc",
            _ => return value.to_string(),
        };
        let tmp = format!("%conv.{}", *var_count);
        *var_count += 1;
        out.push_str(&format!("  {tmp} = {instruction} {from} {value} to {to}\n"));
        tmp
    }

    fn ir_type_to_llvm(&self, typ: &IrType) -> String {
        match typ {
            IrType::Void => "void".to_string(),
            IrType::Bool => "i1".to_string(),
            IrType::I8 | IrType::U8 => "i8".to_string(),
            IrType::I16 | IrType::U16 => "i16".to_string(),
            IrType::I32 | IrType::U32 => "i32".to_string(),
            IrType::I64 | IrType::U64 => "i64".to_string(),
            IrType::F32 => "float".to_string(),
            IrType::F64 => "double".to_string(),
            IrType::Pointer(_inner) | IrType::MutPointer(_inner) => format!("ptr"),
            IrType::Array(elem, n) => format!("[{} x {}]", n, self.ir_type_to_llvm(elem)),
            IrType::Struct(name) => format!("%struct.{}*", name),
            IrType::Tensor(elem, dims) => {
                let elem_ll = self.ir_type_to_llvm(elem);
                let total: usize = dims.iter().product();
                format!("[{} x {}]", total, elem_ll)
            }
            IrType::Named(_) => "ptr".to_string(),
            IrType::Str => "ptr".to_string(),
            IrType::Infer => "i32".to_string(),
        }
    }

    fn ir_expr_to_llvm(
        &mut self,
        out: &mut String,
        var_count: &mut usize,
        expr: &IrExpr,
    ) -> String {
        match expr {
            IrExpr::ConstInt(n, ..) => n.to_string(),
            IrExpr::ConstFloat(n, t) => match t {
                IrType::F32 => format!("bitcast (i32 {} to float)", (*n as f32).to_bits()),
                _ => format!("bitcast (i64 {} to double)", n.to_bits()),
            },
            IrExpr::ConstBool(b) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            IrExpr::ConstString(s) => self.string_ref(s),
            IrExpr::Var(name, t) => {
                let lt = self.ir_type_to_llvm(t);
                let tmp = format!("%{}.load.{}", name, *var_count);
                *var_count += 1;
                if let Some(global_name) = self.global_vars.get(name) {
                    out.push_str(&format!("  {} = load {}, ptr @{}\n", tmp, lt, global_name));
                } else {
                    out.push_str(&format!("  {} = load {}, ptr %{}\n", tmp, lt, name));
                }
                tmp
            }
            IrExpr::Binary(op, left, right, t) => {
                let l = self.ir_expr_to_llvm(out, var_count, left);
                let r = self.ir_expr_to_llvm(out, var_count, right);
                let lt = self.ir_type_to_llvm(t);
                let tmp = format!("%binop.{}", *var_count);
                *var_count += 1;
                let operand_lt = self.ir_expr_to_llvm_type(left);
                let res_lt = match t {
                    IrType::Bool => "i1".to_string(),
                    _ => lt,
                };
                let float = matches!(operand_lt.as_str(), "float" | "double");
                let (op_str, needs_type) = match op {
                    IrBinOp::Eq if float => ("fcmp oeq".to_string(), true),
                    IrBinOp::Ne if float => ("fcmp une".to_string(), true),
                    IrBinOp::Lt if float => ("fcmp olt".to_string(), true),
                    IrBinOp::Le if float => ("fcmp ole".to_string(), true),
                    IrBinOp::Gt if float => ("fcmp ogt".to_string(), true),
                    IrBinOp::Ge if float => ("fcmp oge".to_string(), true),
                    IrBinOp::Add if float => (format!("fadd {res_lt}"), false),
                    IrBinOp::Sub if float => (format!("fsub {res_lt}"), false),
                    IrBinOp::Mul if float => (format!("fmul {res_lt}"), false),
                    IrBinOp::Div if float => (format!("fdiv {res_lt}"), false),
                    IrBinOp::Eq => ("icmp eq".to_string(), true),
                    IrBinOp::Ne => ("icmp ne".to_string(), true),
                    IrBinOp::Lt => ("icmp slt".to_string(), true),
                    IrBinOp::Le => ("icmp sle".to_string(), true),
                    IrBinOp::Gt => ("icmp sgt".to_string(), true),
                    IrBinOp::Ge => ("icmp sge".to_string(), true),
                    IrBinOp::And => ("and i1".to_string(), false),
                    IrBinOp::Or => ("or i1".to_string(), false),
                    _ => (
                        match op {
                            IrBinOp::Add => format!("add {}", res_lt),
                            IrBinOp::Sub => format!("sub {}", res_lt),
                            IrBinOp::Mul => format!("mul {}", res_lt),
                            IrBinOp::Div => format!("sdiv {}", res_lt),
                            IrBinOp::Mod => format!("srem {}", res_lt),
                            IrBinOp::BitAnd => format!("and {}", res_lt),
                            IrBinOp::BitOr => format!("or {}", res_lt),
                            IrBinOp::BitXor => format!("xor {}", res_lt),
                            IrBinOp::Shl => format!("shl {}", res_lt),
                            IrBinOp::Shr => format!("ashr {}", res_lt),
                            _ => format!("add {}", res_lt),
                        },
                        false,
                    ),
                };
                if needs_type {
                    out.push_str(&format!(
                        "  {} = {} {} {}, {}\n",
                        tmp, op_str, operand_lt, l, r
                    ));
                } else {
                    out.push_str(&format!("  {} = {} {}, {}\n", tmp, op_str, l, r));
                }
                tmp
            }
            IrExpr::Unary(op, inner, _) => {
                let typ = self.ir_expr_to_llvm_type(inner);
                let value = self.ir_expr_to_llvm(out, var_count, inner);
                let tmp = format!("%unop.{}", *var_count);
                *var_count += 1;
                let operation = match op {
                    IrUnOp::Neg if matches!(typ.as_str(), "float" | "double") => {
                        format!("fneg {typ} {value}")
                    }
                    IrUnOp::Neg => format!("sub {typ} 0, {value}"),
                    IrUnOp::Not => format!("xor i1 {value}, true"),
                    IrUnOp::BitNot => format!("xor {typ} {value}, -1"),
                };
                out.push_str(&format!("  {tmp} = {operation}\n"));
                tmp
            }
            IrExpr::Field(recv, field, _) => {
                let recv_str = self.ir_expr_to_llvm(out, var_count, recv);
                format!(
                    "getelementptr inbounds {}, ptr {}, i32 0, i32 {}",
                    self.ir_expr_to_llvm_type(recv),
                    recv_str,
                    field
                )
            }
            IrExpr::Index(target, indices, _) => {
                let target_str = self.ir_expr_to_llvm(out, var_count, target);
                let idx_strs: Vec<String> = indices
                    .iter()
                    .map(|i| self.ir_expr_to_llvm(out, var_count, i))
                    .collect();
                format!(
                    "getelementptr inbounds {}, ptr {}, {}",
                    self.ir_expr_to_llvm_type(target),
                    target_str,
                    idx_strs.join(", ")
                )
            }
            IrExpr::Call(name, args, _) => {
                let arg_strs: Vec<String> = args
                    .iter()
                    .map(|a| {
                        format!(
                            "{} {}",
                            self.ir_expr_to_llvm_type(a),
                            self.ir_expr_to_llvm(out, var_count, a)
                        )
                    })
                    .collect();
                // Each argument goes to the console function for its type.
                let args = if matches!(name.as_str(), "print" | "println") {
                    for (arg, source) in arg_strs.iter().zip(args) {
                        if let IrExpr::Var(name, _) = source {
                            if let Some(n) = self.tensor_sizes.get(name) {
                                out.push_str(&format!(
                                    "  call void @ghost_print_tensor(ptr %{name}, i32 {n})\n"
                                ));
                                continue;
                            }
                        }
                        // Only tensors have a type with spaces in it.
                        let (typ, value) = arg.split_once(' ').unwrap();
                        let unsigned = is_unsigned(source);
                        let (function, to) = match typ {
                            "ptr" => ("ghost_print_str", "ptr"),
                            "float" | "double" => ("ghost_print_float", "float"),
                            "i64" if unsigned => ("ghost_print_u64", "i64"),
                            "i64" => ("ghost_print_i64", "i64"),
                            "i32" if unsigned => ("ghost_print_u64", "i64"),
                            _ => ("ghost_print_int", "i32"),
                        };
                        let value = self.convert(out, var_count, value, typ, to, unsigned);
                        out.push_str(&format!("  call void @{function}({to} {value})\n"));
                    }
                    String::new()
                } else {
                    arg_strs.join(", ")
                };
                let ret_lt = self.ir_expr_to_llvm_type(expr);
                if ret_lt == "void" {
                    out.push_str(&format!("  call void @{}({})\n", name, args));
                    String::new()
                } else {
                    let tmp = format!("%call.{}", *var_count);
                    *var_count += 1;
                    out.push_str(&format!(
                        "  {} = call {} @{}({})\n",
                        tmp, ret_lt, name, args
                    ));
                    tmp
                }
            }
            IrExpr::Load(ptr) => {
                let ptr_str = self.ir_expr_to_llvm(out, var_count, ptr);
                let ptr_typ = self.ir_expr_to_llvm_type(ptr);
                let tmp = format!("%load.{}", *var_count);
                *var_count += 1;
                out.push_str(&format!("  {} = load {}, ptr {}\n", tmp, ptr_typ, ptr_str));
                tmp
            }
            IrExpr::Borrow(expr, _) => {
                // Borrow: return the address of the expression
                self.ir_expr_to_llvm_addr(out, var_count, expr)
            }
            IrExpr::Deref(expr) => {
                // Deref: load from pointer
                let ptr_str = self.ir_expr_to_llvm(out, var_count, expr);
                let ptr_typ = self.ir_expr_to_llvm_type(expr);
                let tmp = format!("%deref.{}", *var_count);
                *var_count += 1;
                out.push_str(&format!("  {} = load {}, ptr {}\n", tmp, ptr_typ, ptr_str));
                tmp
            }
            IrExpr::Cast(expr, typ) => {
                let val = self.ir_expr_to_llvm(out, var_count, expr);
                let from_lt = self.ir_expr_to_llvm_type(expr);
                let to_lt = self.ir_type_to_llvm(typ);
                let tmp = format!("%cast.{}", *var_count);
                *var_count += 1;
                out.push_str(&format!(
                    "  {} = fptosi {} {} to {}\n",
                    tmp, from_lt, val, to_lt
                ));
                tmp
            }
            IrExpr::MethodCall(receiver, method, _args, _) => match method.as_str() {
                "show" | "print" => {
                    match receiver.as_ref() {
                        IrExpr::Var(name, _) => {
                            let n = self.tensor_sizes.get(name).copied().unwrap_or(0);
                            out.push_str(&format!(
                                "  call void @ghost_tensor_show(ptr %{}, i32 {})\n",
                                name, n
                            ));
                        }
                        _ => {
                            let r = self.ir_expr_to_llvm(out, var_count, receiver);
                            out.push_str(&format!(
                                "  call void @ghost_tensor_show(ptr {}, i32 0)\n",
                                r
                            ));
                        }
                    }
                    String::new()
                }
                _ => {
                    let _r = self.ir_expr_to_llvm(out, var_count, receiver);
                    "0".to_string()
                }
            },
            _ => "0".to_string(),
        }
    }

    fn ir_expr_to_llvm_addr(
        &mut self,
        out: &mut String,
        var_count: &mut usize,
        expr: &IrExpr,
    ) -> String {
        match expr {
            IrExpr::Var(name, _) => {
                if let Some(global_name) = self.global_vars.get(name) {
                    format!("@{}", global_name)
                } else {
                    format!("%{}", name)
                }
            }
            IrExpr::Field(recv, field, _) => {
                format!(
                    "getelementptr inbounds {}, ptr {}, i32 0, i32 {}",
                    self.ir_expr_to_llvm_type(recv),
                    self.ir_expr_to_llvm_addr(out, var_count, recv),
                    field
                )
            }
            IrExpr::Index(target, indices, _) => {
                let idx_strs: Vec<String> = indices
                    .iter()
                    .map(|i| self.ir_expr_to_llvm(out, var_count, i))
                    .collect();
                format!(
                    "getelementptr inbounds {}, ptr {}, {}",
                    self.ir_expr_to_llvm_type(target),
                    self.ir_expr_to_llvm_addr(out, var_count, target),
                    idx_strs.join(", ")
                )
            }
            IrExpr::Load(ptr) => self.ir_expr_to_llvm(out, var_count, ptr),
            IrExpr::Deref(ptr) => self.ir_expr_to_llvm(out, var_count, ptr),
            e => self.ir_expr_to_llvm(out, var_count, e),
        }
    }

    fn tensor_target_addr(
        &mut self,
        out: &mut String,
        var_count: &mut usize,
        target: &IrExpr,
    ) -> (String, usize) {
        match target {
            IrExpr::Var(name, _) => {
                if let Some(&n) = self.tensor_sizes.get(name) {
                    let addr = self.ir_expr_to_llvm_addr(out, var_count, target);
                    (format!("ptr {}", addr), n)
                } else {
                    let t = self.ir_expr_to_llvm(out, var_count, target);
                    (format!("ptr {}", t), 0)
                }
            }
            _ => {
                let t = self.ir_expr_to_llvm(out, var_count, target);
                (format!("ptr {}", t), 0)
            }
        }
    }

    fn ir_expr_to_llvm_type(&self, expr: &IrExpr) -> String {
        match expr {
            IrExpr::ConstInt(_, t) => self.ir_type_to_llvm(t),
            IrExpr::ConstFloat(_, t) => self.ir_type_to_llvm(t),
            IrExpr::ConstBool(_) => "i1".to_string(),
            IrExpr::ConstString(_) => "ptr".to_string(),
            IrExpr::Var(_, t) => self.ir_type_to_llvm(t),
            IrExpr::Binary(_, _, _, t) => match t {
                IrType::Bool => "i1".to_string(),
                t => self.ir_type_to_llvm(t),
            },
            IrExpr::Unary(_, _, t) => self.ir_type_to_llvm(t),
            IrExpr::Call(_, _, t) => self.ir_type_to_llvm(t),
            IrExpr::Field(_, _, t) => self.ir_type_to_llvm(t),
            IrExpr::Index(_, _, t) => self.ir_type_to_llvm(t),
            IrExpr::Load(_) => "i32".to_string(),
            IrExpr::Cast(_, t) => self.ir_type_to_llvm(t),
            IrExpr::AddrOf(_) => "ptr".to_string(),
            IrExpr::Borrow(_, _) => "ptr".to_string(),
            IrExpr::Deref(e) => {
                let t = self.ir_expr_to_llvm_type(e);
                t
            }
            _ => "i32".to_string(),
        }
    }
}

fn is_unsigned(expr: &IrExpr) -> bool {
    match expr {
        IrExpr::ConstBool(_) => true,
        IrExpr::ConstInt(_, t)
        | IrExpr::Var(_, t)
        | IrExpr::Binary(_, _, _, t)
        | IrExpr::Unary(_, _, t)
        | IrExpr::Call(_, _, t)
        | IrExpr::Field(_, _, t)
        | IrExpr::Index(_, _, t)
        | IrExpr::Cast(_, t) => matches!(
            t,
            IrType::Bool | IrType::U8 | IrType::U16 | IrType::U32 | IrType::U64
        ),
        _ => false,
    }
}

pub fn emit(module: &IrModule, target: &Target) -> String {
    let mut out = String::new();
    let triple = target.llvm_triple();

    let mut emitter = LlvmEmitter::new();
    emitter.register_strings_in_module(module);

    out.push_str(&format!("; Ghost compiler v0.1 - LLVM IR\n"));
    out.push_str(&format!("target triple = \"{}\"\n", triple));
    out.push_str("\n");

    // Share return types with the front end and emit in a reproducible order.
    let mut builtins: Vec<_> = crate::typecheck::builtins_map().into_iter().collect();
    builtins.sort_unstable_by_key(|(name, _)| *name);
    for (name, info) in builtins {
        if matches!(
            name,
            "ghost_wait_ms"
                | "ghost_reward"
                | "ghost_punish"
                | "ghost_mutate_lifecycle"
                | "ghost_tensor_show"
        ) || module.functions.iter().any(|f| f.name == name)
        {
            continue;
        }
        let ret = emitter.ir_type_to_llvm(&info.return_type);
        let params = if matches!(name, "print" | "println") {
            ""
        } else {
            "..."
        };
        out.push_str(&format!("declare {ret} @{name}({params})\n"));
    }
    out.push_str("declare void @ghost_wait_ms(i32)\n");
    out.push_str("declare void @ghost_reward(ptr, i32, float)\n");
    out.push_str("declare void @ghost_punish(ptr, i32, float)\n");
    out.push_str("declare void @ghost_mutate_lifecycle(ptr, i32, float)\n");
    out.push_str("declare void @ghost_tensor_show(ptr, i32)\n");
    out.push_str("declare void @ghost_print_str(ptr)\n");
    out.push_str("declare void @ghost_print_int(i32)\n");
    out.push_str("declare void @ghost_print_i64(i64)\n");
    out.push_str("declare void @ghost_print_u64(i64)\n");
    out.push_str("declare void @ghost_print_float(float)\n");
    out.push_str("declare void @ghost_print_tensor(ptr, i32)\n");
    out.push_str("\n");

    emitter.emit_string_globals(&mut out);

    for st in &module.struct_types {
        emitter.emit_struct_type(&mut out, st);
    }

    for g in &module.globals {
        emitter.emit_global(&mut out, g);
    }

    for f in &module.functions {
        emitter.emit_function(&mut out, f);
    }

    out
}
