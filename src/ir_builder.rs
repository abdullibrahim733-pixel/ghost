use crate::ast::*;
use crate::ir::*;
use crate::typecheck::{builtins_map, BuiltinInfo, SymbolTable};
use std::collections::{HashMap, HashSet};

pub struct IrBuilder {
    symbols: SymbolTable,
    builtins: HashMap<&'static str, BuiltinInfo>,
    locals: HashMap<String, IrType>,
    /// Source name to the name used in the IR, for the variables in scope.
    names: HashMap<String, String>,
    /// Every IR name declared in the current task. The backends need them unique.
    declared: HashSet<String>,
    loop_labels: Vec<String>,
    loop_count: usize,
    arena_vars: HashMap<String, Vec<String>>,
}

impl IrBuilder {
    pub fn new(symbols: SymbolTable) -> Self {
        IrBuilder {
            symbols,
            builtins: builtins_map(),
            locals: HashMap::new(),
            names: HashMap::new(),
            declared: HashSet::new(),
            loop_labels: Vec::new(),
            loop_count: 0,
            arena_vars: HashMap::new(),
        }
    }

    pub fn lower(&mut self, program: &Program) -> IrModule {
        let mut struct_types = Vec::new();
        let mut globals = Vec::new();
        let mut functions = Vec::new();
        let mut arena_globals = Vec::new();

        for decl in &program.decls {
            match decl {
                Decl::Struct { name, fields, .. } => {
                    struct_types.push(self.lower_struct(name, fields));
                }
                Decl::AsyncTask {
                    name, params, body, ..
                } => {
                    functions.push(self.lower_task(name, params, body));
                }
                Decl::Static {
                    name, typ, init, ..
                } => {
                    globals.push(self.lower_static(name, typ, init));
                }
                Decl::GlobalLet {
                    name,
                    typ,
                    init,
                    mutable,
                    ..
                } => {
                    globals.push(self.lower_global_let(name, typ, init, *mutable));
                }
                Decl::Arena {
                    name, size, region, ..
                } => {
                    // Emit an arena as a global byte array
                    let arena_name = format!("arena_{}", name.name);
                    arena_globals.push(IrGlobal {
                        name: arena_name.clone(),
                        typ: IrType::Array(Box::new(IrType::U8), *size as usize),
                        is_plastic: false,
                        memory_region: region.clone(),
                        init: None,
                        is_constant: false,
                    });
                    self.arena_vars.insert(name.name.clone(), Vec::new());
                }
            }
        }

        globals.extend(arena_globals);

        IrModule {
            name: "main".to_string(),
            struct_types,
            globals,
            functions,
        }
    }

    fn lower_struct(&mut self, name: &Ident, fields: &[StructField]) -> IrStructType {
        IrStructType {
            name: name.name.clone(),
            fields: fields
                .iter()
                .map(|f| {
                    let typ = self.resolve_ast_type(f.typ.as_ref());
                    IrField {
                        name: f.name.name.clone(),
                        typ,
                        is_plastic: false,
                    }
                })
                .collect(),
        }
    }

    fn lower_task(&mut self, name: &Ident, params: &[Param], body: &[Stmt]) -> IrFunction {
        let mut ir_params = Vec::new();
        for p in params {
            let typ = self.resolve_ast_type(p.typ.as_ref());
            ir_params.push(IrParam {
                name: p.name.name.clone(),
                typ,
                memory_region: p.region.clone(),
            });
        }

        self.loop_labels.clear();
        self.loop_count = 0;
        self.locals.clear();
        self.names.clear();
        self.declared.clear();
        for p in &ir_params {
            self.declared.insert(p.name.clone());
            self.locals.insert(p.name.clone(), p.typ.clone());
        }
        let ir_body = self.lower_stmts(body);

        IrFunction {
            name: name.name.clone(),
            params: ir_params,
            body: ir_body,
            return_type: IrType::Void,
            is_task: true,
        }
    }

    fn lower_static(
        &mut self,
        name: &Ident,
        _typ: &Option<Type>,
        _init: &Option<Box<Expr>>,
    ) -> IrGlobal {
        let typ = self.resolve_name_type(&name.name).unwrap_or(IrType::Infer);
        IrGlobal {
            name: name.name.clone(),
            typ,
            is_plastic: false,
            memory_region: MemoryRegion::Flash,
            init: None,
            is_constant: true,
        }
    }

    fn lower_global_let(
        &mut self,
        name: &Ident,
        typ: &Option<Type>,
        init: &Option<Box<Expr>>,
        mutable: bool,
    ) -> IrGlobal {
        let ir_typ = if let Some(t) = typ {
            self.resolve_ast_type(Some(t))
        } else if let Some(var_info) = self.symbols.globals.get(&name.name) {
            var_info.typ.clone()
        } else {
            self.infer_expr_type(init.as_ref().map(|e| e.as_ref()))
        };

        IrGlobal {
            name: name.name.clone(),
            typ: ir_typ,
            is_plastic: false,
            memory_region: if mutable {
                MemoryRegion::Sram
            } else {
                MemoryRegion::Flash
            },
            init: init.as_ref().map(|e| self.lower_expr(e.as_ref())),
            is_constant: !mutable,
        }
    }

    fn lower_stmts(&mut self, stmts: &[Stmt]) -> Vec<IrStmt> {
        stmts.iter().filter_map(|s| self.lower_stmt(s)).collect()
    }

    /// Lower a nested block. A variable declared inside hides an outer one of the
    /// same name only until the block ends.
    fn lower_block(&mut self, stmts: &[Stmt]) -> Vec<IrStmt> {
        let names: Vec<_> = (self.locals.iter())
            .map(|(name, typ)| (name.clone(), typ.clone(), self.ir_name(name)))
            .collect();
        let body = self.lower_stmts(stmts);
        for (name, typ, ir_name) in names {
            self.locals.insert(name.clone(), typ);
            self.names.insert(name, ir_name);
        }
        body
    }

    fn ir_name(&self, name: &str) -> String {
        self.names.get(name).cloned().unwrap_or(name.to_string())
    }

    /// Declare a variable and return its IR name: `t`, or `t_2` if `t` is taken.
    fn declare(&mut self, name: &str) -> String {
        let mut ir_name = name.to_string();
        let mut n = 1;
        while self.declared.contains(&ir_name)
            || (n > 1
                && (self.symbols.globals.contains_key(&ir_name)
                    || self.symbols.tasks.contains_key(&ir_name)))
        {
            n += 1;
            ir_name = format!("{name}_{n}");
        }
        self.declared.insert(ir_name.clone());
        self.names.insert(name.to_string(), ir_name.clone());
        ir_name
    }

    fn lower_stmt(&mut self, stmt: &Stmt) -> Option<IrStmt> {
        Some(match stmt {
            Stmt::Let {
                name,
                typ,
                init,
                region,
                mutable,
                plastic,
                ..
            } => {
                let mut ir_typ = if let Some(t) = typ {
                    self.resolve_ast_type(Some(t))
                } else if let Some(init_expr) = init {
                    self.infer_expr_type(Some(init_expr.as_ref()))
                } else {
                    IrType::Infer
                };
                let ir_init = init.as_ref().map(|e| self.lower_expr(e.as_ref()));
                // Literals and names are settled above. Take the type of anything
                // else, such as `x * 0.5`, from the lowered expression.
                if let (IrType::Infer, Some(value)) = (&ir_typ, &ir_init) {
                    ir_typ = self.expr_type(value);
                }
                self.locals.insert(name.name.clone(), ir_typ.clone());
                IrStmt::VarDecl(
                    self.declare(&name.name),
                    ir_typ,
                    ir_init,
                    *mutable,
                    *plastic,
                    region.clone(),
                )
            }
            Stmt::Assign { target, value, .. } => IrStmt::Assign(
                self.lower_expr(target.as_ref()),
                self.lower_expr(value.as_ref()),
            ),
            Stmt::Expr(expr) => IrStmt::Expr(self.lower_expr(expr.as_ref())),
            Stmt::Wait { expr, .. } => match expr.as_ref() {
                Expr::BinOp { left, right, .. } => {
                    let duration = self.eval_const_int(left.as_ref());
                    let _unit = self.eval_unit_name(right.as_ref());
                    IrStmt::Wait(duration, 0)
                }
                _ => {
                    let duration = self.eval_const_int(expr.as_ref());
                    IrStmt::Wait(duration, 0)
                }
            },
            Stmt::Reward {
                target,
                activation,
                amount,
                ..
            } => IrStmt::Reward(
                self.lower_expr(target.as_ref()),
                self.lower_expr(activation.as_ref()),
                self.lower_expr(amount.as_ref()),
            ),
            Stmt::Punish {
                target,
                activation,
                amount,
                ..
            } => IrStmt::Punish(
                self.lower_expr(target.as_ref()),
                self.lower_expr(activation.as_ref()),
                self.lower_expr(amount.as_ref()),
            ),
            Stmt::MutateLifecycle {
                target, threshold, ..
            } => IrStmt::MutateLifecycle(
                self.lower_expr(target.as_ref()),
                self.lower_expr(threshold.as_ref()),
            ),
            Stmt::If {
                cond,
                then,
                elifs,
                else_,
                ..
            } => {
                let first = (self.lower_expr(cond.as_ref()), self.lower_block(then));
                let rest: Vec<_> = elifs
                    .iter()
                    .map(|(cond, body)| (self.lower_expr(cond), self.lower_block(body)))
                    .collect();
                let mut else_body = else_
                    .as_ref()
                    .map(|e| self.lower_block(e))
                    .unwrap_or_default();
                // Each `elif` is an `if` inside the `else` of the one before it.
                for (cond, body) in rest.into_iter().rev() {
                    else_body = vec![IrStmt::If(cond, body, else_body)];
                }
                IrStmt::If(first.0, first.1, else_body)
            }
            Stmt::Loop { body, .. } => {
                let label = format!("loop_{}", self.loop_count);
                self.loop_count += 1;
                self.loop_labels.push(label.clone());
                let ir_body = self.lower_block(body);
                self.loop_labels.pop();
                IrStmt::Loop(label, ir_body)
            }
            Stmt::Block { stmts, .. } => IrStmt::Block(self.lower_block(stmts)),
            Stmt::Break(..) => IrStmt::Break(self.loop_labels.last().cloned()),
            Stmt::Continue(..) => IrStmt::Continue(self.loop_labels.last().cloned()),
            Stmt::Return { value, .. } => {
                IrStmt::Return(value.as_ref().map(|e| self.lower_expr(e.as_ref())))
            }
            Stmt::Run { task, .. } => match task.as_ref() {
                Expr::Call { callee, args, .. } => {
                    let name = match callee.as_ref() {
                        Expr::Ident(id) => id.name.clone(),
                        _ => format!("{:?}", callee),
                    };
                    let ir_args = args.iter().map(|a| self.lower_expr(a)).collect();
                    IrStmt::Run(name, ir_args)
                }
                _ => IrStmt::Run(format!("{:?}", task), Vec::new()),
            },
        })
    }

    fn lower_expr(&self, expr: &Expr) -> IrExpr {
        match expr {
            Expr::IntLit(n, _) => IrExpr::ConstInt(*n, IrType::I32),
            Expr::FloatLit(n, _) => IrExpr::ConstFloat(*n, IrType::F32),
            Expr::StringLit(s, _) => IrExpr::ConstString(s.clone()),
            Expr::BoolLit(b, _) => IrExpr::ConstBool(*b),
            Expr::Ident(ident) => IrExpr::Var(
                self.ir_name(&ident.name),
                self.resolve_name_type(&ident.name).unwrap_or(IrType::Infer),
            ),
            Expr::BinOp {
                op, left, right, ..
            } => {
                let l = self.lower_expr(left.as_ref());
                let r = self.lower_expr(right.as_ref());
                let ir_op = self.lower_binop(op);
                let typ = self.binary_result_type(&ir_op, &l, &r);
                IrExpr::Binary(ir_op, Box::new(l), Box::new(r), typ)
            }
            Expr::UnOp { op, expr, .. } => {
                let e = match self.lower_expr(expr.as_ref()) {
                    // Literals are i32 by default, which would cut this one.
                    IrExpr::ConstInt(n, _) if n > i32::MAX as i64 => {
                        IrExpr::ConstInt(n, IrType::I64)
                    }
                    e => e,
                };
                let typ = self.expr_type(&e);
                IrExpr::Unary(self.lower_unop(op), Box::new(e), typ)
            }
            Expr::Call { callee, args, .. } => {
                if let Expr::FieldAccess {
                    receiver, field, ..
                } = callee.as_ref()
                {
                    let _recv = self.lower_expr(receiver.as_ref());
                    let ir_args: Vec<IrExpr> = args.iter().map(|a| self.lower_expr(a)).collect();
                    let name = format!("{}::{}", self.expr_name(receiver), field.name);
                    return IrExpr::Call(name, ir_args, IrType::Infer);
                }
                let name = match callee.as_ref() {
                    Expr::Ident(id) => id.name.clone(),
                    _ => format!("{:?}", callee),
                };
                let ir_args = args.iter().map(|a| self.lower_expr(a)).collect();
                let result = if self.symbols.tasks.contains_key(&name) {
                    IrType::Void
                } else {
                    self.builtins
                        .get(name.as_str())
                        .map(|b| b.return_type.clone())
                        .unwrap_or(IrType::Infer)
                };
                IrExpr::Call(name, ir_args, result)
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                let recv = self.lower_expr(receiver.as_ref());
                let ir_args = args.iter().map(|a| self.lower_expr(a)).collect();
                IrExpr::MethodCall(Box::new(recv), method.name.clone(), ir_args, IrType::Infer)
            }
            Expr::FieldAccess {
                receiver, field, ..
            } => {
                let recv = self.lower_expr(receiver.as_ref());
                let ftyp = self.infer_field_type(&recv, &field.name);
                IrExpr::Field(Box::new(recv), field.name.clone(), ftyp)
            }
            Expr::Index {
                target, indices, ..
            } => {
                let t = self.lower_expr(target.as_ref());
                let idxs = indices
                    .iter()
                    .map(|i| Box::new(self.lower_expr(i.as_ref())))
                    .collect();
                let elem_typ = self.infer_elem_type(&t);
                IrExpr::Index(Box::new(t), idxs, elem_typ)
            }
            Expr::Borrow {
                target, mutable, ..
            } => {
                let inner = self.lower_expr(target.as_ref());
                IrExpr::Borrow(Box::new(inner), *mutable)
            }
            Expr::Deref { target, .. } => {
                let inner = self.lower_expr(target.as_ref());
                IrExpr::Deref(Box::new(inner))
            }
            Expr::Match { expr, arms, .. } => {
                let disc = self.lower_expr(expr.as_ref());
                let _disc_type = self.expr_type(&disc);
                let arms_lowered: Vec<IrArm> = arms
                    .iter()
                    .map(|arm| IrArm {
                        pattern: arm.pattern.clone(),
                        body: self.lower_expr(arm.body.as_ref()),
                    })
                    .collect();
                IrExpr::Match(Box::new(disc), arms_lowered)
            }
            Expr::GenericType { name, args: _, .. } => {
                let tname = name.name.clone();
                IrExpr::Var(tname.clone(), IrType::Named(tname))
            }
            _ => IrExpr::ConstInt(0, IrType::Void),
        }
    }

    fn lower_binop(&self, op: &BinOp) -> IrBinOp {
        match op {
            BinOp::Add => IrBinOp::Add,
            BinOp::Sub => IrBinOp::Sub,
            BinOp::Mul => IrBinOp::Mul,
            BinOp::Div => IrBinOp::Div,
            BinOp::Mod => IrBinOp::Mod,
            BinOp::Eq => IrBinOp::Eq,
            BinOp::Ne => IrBinOp::Ne,
            BinOp::Lt => IrBinOp::Lt,
            BinOp::Le => IrBinOp::Le,
            BinOp::Gt => IrBinOp::Gt,
            BinOp::Ge => IrBinOp::Ge,
            BinOp::And => IrBinOp::And,
            BinOp::Or => IrBinOp::Or,
            BinOp::BitAnd => IrBinOp::BitAnd,
            BinOp::BitOr => IrBinOp::BitOr,
            BinOp::BitXor => IrBinOp::BitXor,
        }
    }

    fn lower_unop(&self, op: &UnOp) -> IrUnOp {
        match op {
            UnOp::Neg => IrUnOp::Neg,
            UnOp::Not => IrUnOp::Not,
            UnOp::BitNot => IrUnOp::BitNot,
        }
    }

    fn resolve_ast_type(&self, typ: Option<&Type>) -> IrType {
        match typ {
            Some(t) => {
                use crate::typecheck::TypeChecker;
                let tc = TypeChecker::new();
                tc.ast_type_to_ir(t)
            }
            None => IrType::Infer,
        }
    }

    fn resolve_name_type(&self, name: &str) -> Option<IrType> {
        if let Some(typ) = self.locals.get(name) {
            return Some(typ.clone());
        }
        if let Some(var_info) = self.symbols.globals.get(name) {
            return Some(var_info.typ.clone());
        }
        if let Some(fn_info) = self.symbols.tasks.get(name) {
            return Some(IrType::Named(format!(
                "fn({})",
                fn_info
                    .params
                    .iter()
                    .map(|p| format!("{:?}", p.typ))
                    .collect::<Vec<_>>()
                    .join(",")
            )));
        }
        if let Some(_struct_info) = self.symbols.structs.get(name) {
            return Some(IrType::Struct(name.to_string()));
        }
        None
    }

    fn infer_expr_type(&self, expr: Option<&Expr>) -> IrType {
        match expr {
            Some(Expr::IntLit(_, _)) => IrType::I32,
            Some(Expr::FloatLit(_, _)) => IrType::F32,
            Some(Expr::BoolLit(_, _)) => IrType::Bool,
            Some(Expr::StringLit(_, _)) => IrType::Str,
            Some(Expr::Ident(id)) => self.resolve_name_type(&id.name).unwrap_or(IrType::Infer),
            _ => IrType::Infer,
        }
    }

    fn binary_result_type(&self, op: &IrBinOp, left: &IrExpr, _right: &IrExpr) -> IrType {
        match op {
            IrBinOp::Eq
            | IrBinOp::Ne
            | IrBinOp::Lt
            | IrBinOp::Le
            | IrBinOp::Gt
            | IrBinOp::Ge
            | IrBinOp::And
            | IrBinOp::Or => IrType::Bool,
            _ => self.expr_type(left),
        }
    }

    fn expr_type(&self, expr: &IrExpr) -> IrType {
        match expr {
            IrExpr::ConstInt(_, t) => t.clone(),
            IrExpr::ConstFloat(_, t) => t.clone(),
            IrExpr::ConstBool(_) => IrType::Bool,
            IrExpr::ConstString(_) => IrType::Str,
            IrExpr::Var(_, t) => t.clone(),
            IrExpr::Binary(_, _, _, t) => t.clone(),
            IrExpr::Unary(_, _, t) => t.clone(),
            IrExpr::Cast(_, t) => t.clone(),
            IrExpr::Call(_, _, t) => t.clone(),
            IrExpr::Field(_, _, t) => t.clone(),
            IrExpr::Index(_, _, t) => t.clone(),
            IrExpr::Load(e) => self.expr_type(e),
            IrExpr::Borrow(e, mutable) => {
                let inner = self.expr_type(e);
                if *mutable {
                    IrType::MutPointer(Box::new(inner))
                } else {
                    IrType::Pointer(Box::new(inner))
                }
            }
            IrExpr::Deref(e) => {
                let t = self.expr_type(e);
                match &t {
                    IrType::Pointer(inner) | IrType::MutPointer(inner) => *inner.clone(),
                    _ => IrType::Infer,
                }
            }
            _ => IrType::Infer,
        }
    }

    fn infer_field_type(&self, _recv: &IrExpr, _field: &str) -> IrType {
        IrType::Infer
    }

    fn infer_elem_type(&self, _t: &IrExpr) -> IrType {
        IrType::Infer
    }

    fn expr_name(&self, expr: &Expr) -> String {
        match expr {
            Expr::Ident(id) => id.name.clone(),
            Expr::FieldAccess {
                receiver, field, ..
            } => {
                format!("{}::{}", self.expr_name(receiver.as_ref()), field.name)
            }
            _ => format!("{:?}", expr),
        }
    }

    fn eval_const_int(&self, expr: &Expr) -> u64 {
        match expr {
            Expr::IntLit(n, _) => *n as u64,
            _ => 0,
        }
    }

    fn eval_unit_name(&self, _expr: &Expr) -> String {
        "ms".to_string()
    }
}
