use crate::ast::*;
use crate::ir::IrType;
use crate::tokenizer::Span;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub fields: Vec<StructFieldInfo>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructFieldInfo {
    pub name: String,
    pub typ: IrType,
    pub mutable: bool,
    pub has_default: bool,
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub params: Vec<ParamInfo>,
    pub return_type: IrType,
    pub is_task: bool,
}

#[derive(Debug, Clone)]
pub struct ParamInfo {
    pub name: String,
    pub typ: IrType,
    pub memory_region: MemoryRegion,
}

#[derive(Debug, Clone)]
pub struct VarInfo {
    pub typ: IrType,
    pub is_plastic: bool,
    pub is_constant: bool,
    pub memory_region: MemoryRegion,
}

#[derive(Debug, Clone)]
pub struct ArenaInfo {
    pub size: i64,
    pub region: MemoryRegion,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct SymbolTable {
    pub structs: HashMap<String, StructInfo>,
    pub tasks: HashMap<String, FnInfo>,
    pub globals: HashMap<String, VarInfo>,
    pub arenas: HashMap<String, ArenaInfo>,
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            structs: HashMap::new(),
            tasks: HashMap::new(),
            globals: HashMap::new(),
            arenas: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BuiltinInfo {
    pub param_count: usize,
    pub return_type: IrType,
}

pub(crate) fn builtins_map() -> HashMap<&'static str, BuiltinInfo> {
    let mut m = HashMap::new();
    let i32 = IrType::I32;
    let void = IrType::Void;
    let _ptr_u8 = IrType::Pointer(Box::new(IrType::U8));
    // GPIO
    m.insert(
        "gpio_mode",
        BuiltinInfo {
            param_count: 2,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "gpio_write",
        BuiltinInfo {
            param_count: 2,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "gpio_read",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "ghost_gpio_set",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "ghost_gpio_get",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "ghost_gpio_mode",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "ghost_wait_ms",
        BuiltinInfo {
            param_count: 1,
            return_type: void.clone(),
        },
    );
    // I2C
    m.insert(
        "i2c_init",
        BuiltinInfo {
            param_count: 3,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "i2c_write",
        BuiltinInfo {
            param_count: 3,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "i2c_read",
        BuiltinInfo {
            param_count: 2,
            return_type: i32.clone(),
        },
    );
    // SPI
    m.insert(
        "spi_init",
        BuiltinInfo {
            param_count: 5,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "spi_transfer",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    // UART
    m.insert(
        "uart_init",
        BuiltinInfo {
            param_count: 3,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "uart_init_pins",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "uart_putc",
        BuiltinInfo {
            param_count: 1,
            return_type: void.clone(),
        },
    );
    m.insert(
        "uart_puts",
        BuiltinInfo {
            param_count: 1,
            return_type: void.clone(),
        },
    );
    m.insert(
        "uart_write",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "uart_read",
        BuiltinInfo {
            param_count: 0,
            return_type: i32.clone(),
        },
    );
    // ST7789 Display
    m.insert(
        "st7789_init",
        BuiltinInfo {
            param_count: 6,
            return_type: void.clone(),
        },
    );
    m.insert(
        "st7789_fill",
        BuiltinInfo {
            param_count: 1,
            return_type: void.clone(),
        },
    );
    m.insert(
        "st7789_fill_rect",
        BuiltinInfo {
            param_count: 5,
            return_type: void.clone(),
        },
    );
    m.insert(
        "st7789_draw_pixel",
        BuiltinInfo {
            param_count: 3,
            return_type: void.clone(),
        },
    );
    m.insert(
        "st7789_set_window",
        BuiltinInfo {
            param_count: 4,
            return_type: void.clone(),
        },
    );
    // MCP23017 GPIO Expander
    m.insert(
        "mcp23017_init",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "mcp23017_pin_mode",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "mcp23017_digital_write",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "mcp23017_digital_read",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    // System
    m.insert(
        "millis",
        BuiltinInfo {
            param_count: 0,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "println",
        BuiltinInfo {
            param_count: 0,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "print",
        BuiltinInfo {
            param_count: 0,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "random",
        BuiltinInfo {
            param_count: 0,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "random_int",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "tensor",
        BuiltinInfo {
            param_count: 1,
            return_type: i32.clone(),
        },
    );
    // Plasticity
    m.insert(
        "ghost_reward",
        BuiltinInfo {
            param_count: 3,
            return_type: void.clone(),
        },
    );
    m.insert(
        "ghost_punish",
        BuiltinInfo {
            param_count: 3,
            return_type: void.clone(),
        },
    );
    m.insert(
        "ghost_mutate_lifecycle",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    // Analog input and on-device learning (runtime/learn/ghost_brain.h)
    for (name, param_count) in [
        ("adc_read", 1),
        ("brain_init", 2),
        ("brain_sample", 1),
        ("brain_act", 0),
        ("brain_predict", 0),
        ("brain_reward", 1),
    ] {
        m.insert(
            name,
            BuiltinInfo {
                param_count,
                return_type: i32.clone(),
            },
        );
    }
    // I2C bit-bang (for MCP23017)
    m.insert(
        "i2c_init_pins",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "spi_init_pins",
        BuiltinInfo {
            param_count: 4,
            return_type: void.clone(),
        },
    );
    m.insert(
        "spi_cs_set",
        BuiltinInfo {
            param_count: 2,
            return_type: void.clone(),
        },
    );
    m.insert(
        "spi_transfer_byte",
        BuiltinInfo {
            param_count: 3,
            return_type: i32.clone(),
        },
    );
    m.insert(
        "spi_write_bytes",
        BuiltinInfo {
            param_count: 4,
            return_type: void.clone(),
        },
    );
    m
}

#[derive(Debug, Clone, PartialEq)]
enum VarStatus {
    /// Variable is fully owned and accessible
    Owned,
    /// Variable has been moved away — further use is an error
    Moved,
    /// Variable is immutably borrowed N times
    BorrowedImm(usize),
    /// Variable is mutably borrowed (exclusive access)
    BorrowedMut,
}

#[derive(Debug, Clone)]
pub struct TypeChecker {
    errors: Vec<String>,
    symbols: SymbolTable,
    builtins: HashMap<&'static str, BuiltinInfo>,
    locals: HashMap<String, IrType>,
    /// Variables in scope that were created with `tensor(n)`.
    tensors: HashSet<String>,
    /// Set while checking the call in `let name = tensor(n)`.
    tensor_allowed: bool,
    /// Ownership / borrow status of each local variable
    var_status: HashMap<String, VarStatus>,
    loop_depth: usize,
    return_type: IrType,
}

impl TypeChecker {
    pub fn new() -> Self {
        TypeChecker {
            errors: Vec::new(),
            symbols: SymbolTable::new(),
            builtins: builtins_map(),
            locals: HashMap::new(),
            tensors: HashSet::new(),
            tensor_allowed: false,
            var_status: HashMap::new(),
            loop_depth: 0,
            return_type: IrType::Void,
        }
    }

    pub fn check(&mut self, program: &Program) -> Result<SymbolTable, Vec<String>> {
        for decl in &program.decls {
            match decl {
                Decl::Struct { name, fields, span } => {
                    self.check_struct(name, fields, span);
                }
                Decl::AsyncTask {
                    name, params, body, ..
                } => {
                    self.check_task(name, params, body);
                }
                Decl::Static {
                    name,
                    typ,
                    init,
                    attributes,
                    span,
                } => {
                    self.check_static(name, typ, init, attributes, span);
                }
                Decl::GlobalLet {
                    name,
                    typ,
                    init,
                    mutable,
                    ..
                } => {
                    self.check_global_let(name, typ, init, *mutable);
                }
                Decl::Arena {
                    name,
                    size,
                    region,
                    span,
                } => {
                    self.symbols.arenas.insert(
                        name.name.clone(),
                        ArenaInfo {
                            size: *size,
                            region: region.clone(),
                            span: span.clone(),
                        },
                    );
                }
            }
        }

        if self.errors.is_empty() {
            Ok(self.symbols.clone())
        } else {
            Err(self.errors.clone())
        }
    }

    fn error_at(&mut self, span: &Span, msg: String) {
        self.errors
            .push(format!("at {}:{}: {}", span.line, span.col, msg));
    }

    // ─── Struct ───

    fn check_struct(&mut self, name: &Ident, fields: &[StructField], _span: &Span) {
        let mut field_infos = Vec::new();
        for f in fields {
            let ftyp = self.resolve_type(f.typ.as_ref());
            field_infos.push(StructFieldInfo {
                name: f.name.name.clone(),
                typ: ftyp,
                mutable: f.mutable,
                has_default: f.default.is_some(),
            });
        }
        self.symbols.structs.insert(
            name.name.clone(),
            StructInfo {
                fields: field_infos,
                span: _span.clone(),
            },
        );
    }

    // ─── Tasks (with expression checking) ───

    fn check_task(&mut self, name: &Ident, params: &[Param], body: &[Stmt]) {
        let mut param_infos = Vec::new();
        self.locals.clear();
        self.tensors.clear();
        self.var_status.clear();
        for p in params {
            let ptyp = self.resolve_type(p.typ.as_ref());
            self.locals.insert(p.name.name.clone(), ptyp.clone());
            self.var_status
                .insert(p.name.name.clone(), VarStatus::Owned);
            param_infos.push(ParamInfo {
                name: p.name.name.clone(),
                typ: ptyp,
                memory_region: p.region.clone(),
            });
        }

        let task_name = name.name.clone();
        if self.symbols.tasks.contains_key(&task_name) {
            self.error_at(&name.span, format!("duplicate task '{}'", task_name));
            return;
        }

        if self.builtins.contains_key(task_name.as_str()) {
            self.error_at(
                &name.span,
                format!("'{task_name}' is a built-in function, choose another task name"),
            );
            return;
        }

        self.return_type = IrType::Void;
        self.loop_depth = 0;

        self.symbols.tasks.insert(
            task_name,
            FnInfo {
                params: param_infos,
                return_type: IrType::Void,
                is_task: true,
            },
        );

        self.check_stmts(body);
    }

    // ─── Statement checking ───

    fn expr_span(expr: &Expr) -> Span {
        match expr {
            Expr::IntLit(_, s) => s.clone(),
            Expr::FloatLit(_, s) => s.clone(),
            Expr::StringLit(_, s) => s.clone(),
            Expr::BoolLit(_, s) => s.clone(),
            Expr::Ident(id) => id.span.clone(),
            Expr::BinOp { span, .. } => span.clone(),
            Expr::UnOp { span, .. } => span.clone(),
            Expr::Call { span, .. } => span.clone(),
            Expr::MethodCall { span, .. } => span.clone(),
            Expr::FieldAccess { span, .. } => span.clone(),
            Expr::Index { span, .. } => span.clone(),
            Expr::Block { span, .. } => span.clone(),
            Expr::If { span, .. } => span.clone(),
            Expr::Annotated { span, .. } => span.clone(),
            Expr::GenericType { span, .. } => span.clone(),
            Expr::Match { span, .. } => span.clone(),
            Expr::Borrow { span, .. } => span.clone(),
            Expr::Deref { span, .. } => span.clone(),
            Expr::Error(s) => s.clone(),
        }
    }

    fn stmt_span(stmt: &Stmt) -> Span {
        match stmt {
            Stmt::Let { span, .. } => span.clone(),
            Stmt::Assign { span, .. } => span.clone(),
            Stmt::Expr(e) => Self::expr_span(e),
            Stmt::Wait { span, .. } => span.clone(),
            Stmt::Reward { span, .. } => span.clone(),
            Stmt::Punish { span, .. } => span.clone(),
            Stmt::MutateLifecycle { span, .. } => span.clone(),
            Stmt::If { span, .. } => span.clone(),
            Stmt::Loop { span, .. } => span.clone(),
            Stmt::Block { span, .. } => span.clone(),
            Stmt::Break(span) => span.clone(),
            Stmt::Continue(span) => span.clone(),
            Stmt::Return { span, .. } => span.clone(),
            Stmt::Run { span, .. } => span.clone(),
        }
    }

    fn is_copy_type(&self, typ: &IrType) -> bool {
        matches!(
            typ,
            IrType::Bool
                | IrType::I8
                | IrType::I16
                | IrType::I32
                | IrType::I64
                | IrType::U8
                | IrType::U16
                | IrType::U32
                | IrType::U64
                | IrType::F32
                | IrType::F64
                | IrType::Void
        )
    }

    /// Check that a variable is accessible (not moved, not mutably borrowed).
    /// Returns true if accessible.
    fn require_accessible(&mut self, name: &str, span: &Span) -> bool {
        match self.var_status.get(name) {
            Some(VarStatus::Moved) => {
                self.error_at(span, format!("use of moved variable '{}'", name));
                false
            }
            Some(VarStatus::BorrowedMut) => {
                self.error_at(
                    span,
                    format!("cannot use '{}' while mutably borrowed", name),
                );
                false
            }
            _ => true,
        }
    }

    /// Check that a variable can be written to (not moved, not borrowed at all).
    fn require_writable(&mut self, name: &str, span: &Span) -> bool {
        match self.var_status.get(name) {
            Some(VarStatus::Moved) => {
                self.error_at(span, format!("cannot assign to moved variable '{}'", name));
                false
            }
            Some(VarStatus::BorrowedImm(_)) => {
                self.error_at(
                    span,
                    format!("cannot assign to '{}' while immutably borrowed", name),
                );
                false
            }
            Some(VarStatus::BorrowedMut) => {
                self.error_at(
                    span,
                    format!("cannot assign to '{}' while mutably borrowed", name),
                );
                false
            }
            _ => true,
        }
    }

    /// Mark a variable as moved (consumed by move).
    fn mark_moved(&mut self, name: &str) {
        if self.var_status.contains_key(name) {
            self.var_status.insert(name.to_string(), VarStatus::Moved);
        }
    }

    /// If expr is a simple variable of non-Copy type, mark it as moved.
    fn consume_if_move(&mut self, expr: &Expr) {
        if let Expr::Ident(id) = expr {
            if let Some(typ) = self.locals.get(&id.name) {
                if !self.is_copy_type(typ) {
                    self.mark_moved(&id.name);
                }
            } else if let Some(vi) = self.symbols.globals.get(&id.name) {
                if !self.is_copy_type(&vi.typ) {
                    self.mark_moved(&id.name);
                }
            }
        }
    }

    fn check_stmts(&mut self, stmts: &[Stmt]) {
        // A variable declared in a block hides an outer one until the block ends.
        let locals = self.locals.clone();
        let tensors = self.tensors.clone();
        let mut hidden: HashMap<String, Option<VarStatus>> = HashMap::new();
        let mut reachable = true;
        for stmt in stmts {
            if !reachable {
                self.error_at(&Self::stmt_span(stmt), "unreachable statement".to_string());
                break;
            }
            if let Stmt::Let { name, .. } = stmt {
                let status = self.var_status.get(&name.name).cloned();
                hidden.entry(name.name.clone()).or_insert(status);
            }
            reachable = self.check_stmt(stmt);
        }
        self.locals = locals;
        self.tensors = tensors;
        for (name, status) in hidden {
            match status {
                Some(status) => self.var_status.insert(name, status),
                None => self.var_status.remove(&name),
            };
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Let {
                name,
                typ,
                init,
                span,
                ..
            } => {
                let declared = typ.as_ref().map(|t| self.resolve_type(Some(t)));
                let creates_tensor = init.as_ref().is_some_and(|e| is_tensor_call(e));
                self.tensor_allowed = creates_tensor;
                let inferred = init.as_ref().map(|e| self.check_value(e));
                self.tensor_allowed = false;

                if let (Some(ref d), Some(ref i)) = (&declared, &inferred) {
                    if !self.types_compatible(d, i) {
                        self.error_at(
                            span,
                            format!(
                                "type mismatch: '{}' declared as {:?} but init has type {:?}",
                                name.name, d, i
                            ),
                        );
                    }
                }

                let resolved = declared.clone().or(inferred).unwrap_or(IrType::Infer);

                // Track move semantics: if init is a non-Copy variable, mark it as moved
                if let Some(init_expr) = init {
                    if !self.is_copy_type(&resolved) {
                        self.consume_if_move(init_expr.as_ref());
                    }
                }

                self.locals.insert(name.name.clone(), resolved.clone());
                self.var_status.insert(name.name.clone(), VarStatus::Owned);
                if creates_tensor {
                    self.tensors.insert(name.name.clone());
                } else {
                    self.tensors.remove(&name.name);
                }
                true
            }
            Stmt::Assign {
                target,
                value,
                span,
                ..
            } => {
                let val_type = self.check_value(value);
                self.reject_tensor(target);
                // Move semantics: if value is a non-Copy variable, mark it as moved
                if !self.is_copy_type(&val_type) {
                    self.consume_if_move(value.as_ref());
                }
                // Check writability of target
                if let Expr::Ident(id) = target.as_ref() {
                    self.require_writable(&id.name, span);
                }
                let target_is_local = match target.as_ref() {
                    Expr::Ident(id) => self.locals.contains_key(&id.name),
                    _ => false,
                };
                if target_is_local {
                    if let Expr::Ident(id) = target.as_ref() {
                        if let Some(target_type) = self.locals.get(&id.name) {
                            if !self.types_compatible(target_type, &val_type) {
                                self.error_at(
                                    span,
                                    format!(
                                        "type mismatch: cannot assign {:?} to '{}' of type {:?}",
                                        val_type, id.name, target_type
                                    ),
                                );
                            }
                        }
                    }
                }
                self.check_expr_type(target);
                true
            }
            Stmt::Expr(expr) => {
                self.check_expr_type(expr);
                true
            }
            Stmt::If {
                cond,
                then,
                elifs,
                else_,
                span,
                ..
            } => {
                let cond_type = self.check_expr_type(cond);
                if cond_type != IrType::Bool {
                    self.error_at(
                        span,
                        format!("if condition must be bool, got {:?}", cond_type),
                    );
                }
                self.check_stmts(then);
                for (e, body) in elifs {
                    let et = self.check_expr_type(e);
                    if et != IrType::Bool {
                        self.error_at(
                            span,
                            format!("else if condition must be bool, got {:?}", et),
                        );
                    }
                    self.check_stmts(body);
                }
                if let Some(else_body) = else_ {
                    self.check_stmts(else_body);
                }
                true
            }
            Stmt::Loop { body, .. } => {
                self.loop_depth += 1;
                self.check_stmts(body);
                self.loop_depth -= 1;
                true
            }
            Stmt::Block { stmts, .. } => {
                self.check_stmts(stmts);
                true
            }
            Stmt::Return { value, span, .. } => {
                if let Some(e) = value {
                    let t = self.check_expr_type(e);
                    if !self.types_compatible(&self.return_type, &t) {
                        self.error_at(
                            span,
                            format!(
                                "return value type {:?} does not match function return type {:?}",
                                t, self.return_type
                            ),
                        );
                    }
                } else if self.return_type != IrType::Void {
                    self.error_at(
                        span,
                        format!("expected return value of type {:?}", self.return_type),
                    );
                }
                false
            }
            Stmt::Wait { expr, span, .. } => {
                let t = self.check_expr_type(expr);
                if !self.is_numeric(&t) {
                    self.error_at(span, format!("wait duration must be numeric, got {:?}", t));
                }
                true
            }
            Stmt::Reward {
                target,
                activation,
                amount,
                span,
                ..
            } => {
                if let Expr::Ident(id) = target.as_ref() {
                    self.require_writable(&id.name, span);
                }
                self.check_expr_type(target);
                self.check_expr_type(activation);
                self.check_expr_type(amount);
                true
            }
            Stmt::Punish {
                target,
                activation,
                amount,
                span,
                ..
            } => {
                if let Expr::Ident(id) = target.as_ref() {
                    self.require_writable(&id.name, span);
                }
                self.check_expr_type(target);
                self.check_expr_type(activation);
                self.check_expr_type(amount);
                true
            }
            Stmt::MutateLifecycle {
                target,
                threshold,
                span,
                ..
            } => {
                if let Expr::Ident(id) = target.as_ref() {
                    self.require_writable(&id.name, span);
                }
                self.check_expr_type(target);
                self.check_expr_type(threshold);
                true
            }
            Stmt::Run { task, .. } => {
                self.check_expr_type(task);
                true
            }
            Stmt::Break(span) => {
                if self.loop_depth == 0 {
                    self.error_at(span, "break outside of loop".to_string());
                }
                false
            }
            Stmt::Continue(span) => {
                if self.loop_depth == 0 {
                    self.error_at(span, "continue outside of loop".to_string());
                }
                false
            }
        }
    }

    // ─── Expression type checking ───

    /// Check an expression whose value is copied or computed with. Boards have no
    /// code for that on whole tensors.
    fn check_value(&mut self, expr: &Expr) -> IrType {
        self.reject_tensor(expr);
        self.check_expr_type(expr)
    }

    fn reject_tensor(&mut self, expr: &Expr) {
        if let Expr::Ident(id) = expr {
            if self.tensors.contains(&id.name) {
                self.error_at(
                    &id.span,
                    format!(
                        "tensor '{}' cannot be copied, assigned, passed or used in arithmetic",
                        id.name
                    ),
                );
            }
        }
    }

    fn check_expr_type(&mut self, expr: &Expr) -> IrType {
        match expr {
            Expr::IntLit(_, _) => IrType::I32,
            Expr::FloatLit(_, _) => IrType::F32,
            Expr::BoolLit(_, _) => IrType::Bool,
            Expr::StringLit(_, _) => IrType::Str,
            Expr::Ident(id) => {
                self.require_accessible(&id.name, &id.span);
                if let Some(typ) = self.locals.get(&id.name) {
                    typ.clone()
                } else if let Some(vi) = self.symbols.globals.get(&id.name) {
                    vi.typ.clone()
                } else {
                    self.error_at(&id.span, format!("undefined variable '{}'", id.name));
                    IrType::Infer
                }
            }
            Expr::BinOp {
                op,
                left,
                right,
                span,
                ..
            } => {
                let l = self.check_value(left);
                let r = self.check_value(right);
                if !self.types_compatible(&l, &r) {
                    self.error_at(
                        span,
                        format!("type mismatch in {:?}: {:?} vs {:?}", op, l, r),
                    );
                }
                match op {
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::And
                    | BinOp::Or => IrType::Bool,
                    _ => l,
                }
            }
            Expr::UnOp { expr: e, .. } => self.check_value(e),
            Expr::Call {
                callee, args, span, ..
            } => {
                if is_tensor_call(expr) && !std::mem::take(&mut self.tensor_allowed) {
                    self.error_at(
                        span,
                        "tensor(n) can only be used as `let name = tensor(n)`".into(),
                    );
                }
                let prints = matches!(callee.as_ref(), Expr::Ident(id)
                    if matches!(id.name.as_str(), "print" | "println"));
                for a in args {
                    if !prints {
                        self.reject_tensor(a);
                    }
                    self.check_expr_type(a);
                }
                if let Expr::Ident(id) = callee.as_ref() {
                    let param_count = {
                        let fi = self.symbols.tasks.get(&id.name);
                        fi.map(|f| f.params.len())
                    };
                    let builtin = self.builtins.get(id.name.as_str());
                    if let Some(expected_count) = param_count {
                        for (i, arg) in args.iter().enumerate() {
                            if i < expected_count {
                                let arg_type = self.check_expr_type(arg);
                                let expected = &self.symbols.tasks[&id.name].params[i].typ;
                                if !self.types_compatible(&arg_type, expected) {
                                    self.error_at(span, format!(
                                        "argument {} type mismatch in call to '{}': expected {:?}, got {:?}",
                                        i, id.name, expected, arg_type
                                    ));
                                }
                            } else {
                                self.check_expr_type(arg);
                            }
                        }
                        if args.len() != expected_count {
                            self.error_at(
                                span,
                                format!(
                                    "argument count mismatch in call to '{}': expected {}, got {}",
                                    id.name,
                                    expected_count,
                                    args.len()
                                ),
                            );
                        }
                    } else if let Some(bi) = builtin {
                        if id.name == "tensor"
                            && args.len() == 1
                            && !matches!(args[0], Expr::IntLit(1..=32768, _))
                        {
                            self.error_at(span, "tensor size must be a literal from 1 to 32768 (128 KiB of f32 storage)".into());
                            return IrType::Infer;
                        }
                        // Both console functions accept any number of already checked arguments.
                        if !matches!(id.name.as_str(), "print" | "println")
                            && args.len() != bi.param_count
                        {
                            self.error_at(
                                span,
                                format!(
                                    "argument count mismatch in call to '{}': expected {}, got {}",
                                    id.name,
                                    bi.param_count,
                                    args.len()
                                ),
                            );
                        }
                    }
                }
                IrType::Infer
            }
            Expr::MethodCall {
                receiver,
                method: _,
                args,
                ..
            } => {
                self.check_expr_type(receiver);
                for a in args {
                    self.check_expr_type(a);
                }
                IrType::Infer
            }
            Expr::FieldAccess {
                receiver,
                field,
                span,
                ..
            } => {
                let recv_type = self.check_expr_type(receiver);
                if let IrType::Struct(sname) = &recv_type {
                    if let Some(si) = self.symbols.structs.get(sname) {
                        for f in &si.fields {
                            if f.name == field.name {
                                return f.typ.clone();
                            }
                        }
                        self.error_at(
                            span,
                            format!("struct '{}' has no field '{}'", sname, field.name),
                        );
                    }
                }
                IrType::Infer
            }
            Expr::Index {
                target, indices, ..
            } => {
                self.check_expr_type(target);
                for i in indices {
                    self.check_expr_type(i);
                }
                IrType::Infer
            }
            Expr::Block { stmts, .. } => {
                self.check_stmts(stmts);
                IrType::Void
            }
            Expr::If {
                cond,
                then,
                elifs,
                else_,
                span,
                ..
            } => {
                let ct = self.check_expr_type(cond);
                if ct != IrType::Bool {
                    self.error_at(span, "if condition must be bool".to_string());
                }
                self.check_expr_type(then);
                for (c, b) in elifs {
                    self.check_expr_type(c);
                    self.check_expr_type(b);
                }
                if let Some(e) = else_ {
                    self.check_expr_type(e);
                }
                IrType::Infer
            }
            Expr::Annotated {
                expr: e, typ, span, ..
            } => {
                let t = self.resolve_type(Some(typ));
                let inner = self.check_expr_type(e);
                if !self.types_compatible(&t, &inner) {
                    self.error_at(
                        span,
                        format!(
                            "annotated type {:?} does not match expression type {:?}",
                            t, inner
                        ),
                    );
                }
                t
            }
            Expr::GenericType { name, args, .. } => {
                for a in args {
                    self.check_expr_type(a);
                }
                IrType::Named(name.name.clone())
            }
            Expr::Match { expr: e, arms, .. } => {
                self.check_expr_type(e);
                for arm in arms {
                    if let Pattern::Ident(id) = &arm.pattern {
                        self.locals.insert(id.name.clone(), IrType::Infer);
                    }
                    self.check_expr_type(&arm.body);
                }
                IrType::Infer
            }
            Expr::Borrow {
                target,
                mutable,
                span,
            } => {
                let inner_typ = self.check_expr_type(target);
                // Track borrow status
                if let Expr::Ident(id) = target.as_ref() {
                    if self.var_status.contains_key(&id.name) {
                        if *mutable {
                            // Mutable borrow: must not already be borrowed
                            match self.var_status.get(&id.name) {
                                Some(VarStatus::BorrowedImm(_)) | Some(VarStatus::BorrowedMut) => {
                                    self.error_at(
                                        span,
                                        format!(
                                            "cannot mutably borrow '{}' — already borrowed",
                                            id.name
                                        ),
                                    );
                                }
                                Some(VarStatus::Moved) => {
                                    self.error_at(
                                        span,
                                        format!("cannot borrow moved variable '{}'", id.name),
                                    );
                                }
                                _ => {
                                    self.var_status
                                        .insert(id.name.clone(), VarStatus::BorrowedMut);
                                }
                            }
                        } else {
                            // Immutable borrow: must not be mutably borrowed
                            match self.var_status.get(&id.name) {
                                Some(VarStatus::BorrowedMut) => {
                                    self.error_at(
                                        span,
                                        format!(
                                            "cannot immutably borrow '{}' — mutably borrowed",
                                            id.name
                                        ),
                                    );
                                }
                                Some(VarStatus::Moved) => {
                                    self.error_at(
                                        span,
                                        format!("cannot borrow moved variable '{}'", id.name),
                                    );
                                }
                                Some(VarStatus::BorrowedImm(count)) => {
                                    self.var_status
                                        .insert(id.name.clone(), VarStatus::BorrowedImm(count + 1));
                                }
                                _ => {
                                    self.var_status
                                        .insert(id.name.clone(), VarStatus::BorrowedImm(1));
                                }
                            }
                        }
                    }
                }
                if *mutable {
                    IrType::MutPointer(Box::new(inner_typ))
                } else {
                    IrType::Pointer(Box::new(inner_typ))
                }
            }
            Expr::Deref { target, span } => {
                let inner = self.check_expr_type(target);
                match &inner {
                    IrType::Pointer(inner_typ) => *inner_typ.clone(),
                    IrType::MutPointer(inner_typ) => *inner_typ.clone(),
                    _ => {
                        self.error_at(
                            span,
                            format!("cannot dereference non-pointer type {:?}", inner),
                        );
                        IrType::Infer
                    }
                }
            }
            Expr::Error(_) => IrType::Infer,
        }
    }

    // ─── Type helpers ───

    fn types_compatible(&self, a: &IrType, b: &IrType) -> bool {
        if *a == IrType::Infer || *b == IrType::Infer {
            return true;
        }
        if *a == *b {
            return true;
        }
        if self.is_integer(a) && self.is_integer(b) {
            return true;
        }
        if self.is_float(a) && self.is_float(b) {
            return true;
        }
        false
    }

    fn is_numeric(&self, t: &IrType) -> bool {
        self.is_integer(t) || self.is_float(t)
    }

    fn is_integer(&self, t: &IrType) -> bool {
        matches!(
            t,
            IrType::I8
                | IrType::I16
                | IrType::I32
                | IrType::I64
                | IrType::U8
                | IrType::U16
                | IrType::U32
                | IrType::U64
        )
    }

    fn is_float(&self, t: &IrType) -> bool {
        matches!(t, IrType::F32 | IrType::F64)
    }

    // ─── Statics and globals ───

    fn check_static(
        &mut self,
        name: &Ident,
        typ: &Option<Type>,
        _init: &Option<Box<Expr>>,
        _attributes: &[Attribute],
        span: &Span,
    ) {
        let styp = match typ {
            Some(t) => self.resolve_type(Some(t)),
            None => {
                self.error_at(
                    span,
                    format!("static '{}' requires explicit type", name.name),
                );
                IrType::Infer
            }
        };
        self.symbols.globals.insert(
            name.name.clone(),
            VarInfo {
                typ: styp,
                is_plastic: false,
                is_constant: true,
                memory_region: MemoryRegion::Flash,
            },
        );
    }

    fn check_global_let(
        &mut self,
        name: &Ident,
        typ: &Option<Type>,
        _init: &Option<Box<Expr>>,
        mutable: bool,
    ) {
        let styp = self.resolve_type(typ.as_ref());
        self.symbols.globals.insert(
            name.name.clone(),
            VarInfo {
                typ: styp,
                is_plastic: false,
                is_constant: !mutable,
                memory_region: if mutable {
                    MemoryRegion::Sram
                } else {
                    MemoryRegion::Flash
                },
            },
        );
    }

    fn resolve_type(&self, typ: Option<&Type>) -> IrType {
        match typ {
            Some(t) => self.ast_type_to_ir(t),
            None => IrType::Infer,
        }
    }

    pub fn ast_type_to_ir(&self, typ: &Type) -> IrType {
        match typ {
            Type::Primitive(p) => match p {
                PrimitiveType::F32 => IrType::F32,
                PrimitiveType::F64 => IrType::F64,
                PrimitiveType::U8 => IrType::U8,
                PrimitiveType::U16 => IrType::U16,
                PrimitiveType::U32 => IrType::U32,
                PrimitiveType::U64 => IrType::U64,
                PrimitiveType::I8 => IrType::I8,
                PrimitiveType::I16 => IrType::I16,
                PrimitiveType::I32 => IrType::I32,
                PrimitiveType::I64 => IrType::I64,
                PrimitiveType::Bool => IrType::Bool,
                PrimitiveType::Unit => IrType::Void,
            },
            Type::Tensor { elem, dims, .. } => {
                let e = self.ast_type_to_ir(elem);
                let d = dims.iter().map(|d| *d as usize).collect();
                IrType::Tensor(Box::new(e), d)
            }
            Type::Pin { port, mode, .. } => {
                let p = self.ast_type_to_ir(port);
                let m = self.ast_type_to_ir(mode);
                IrType::Named(format!(
                    "Pin<{}, {}>",
                    self.ir_type_name(&p),
                    self.ir_type_name(&m)
                ))
            }
            Type::Named(ident) => IrType::Named(ident.name.clone()),
            Type::Ref { inner, .. } => IrType::Pointer(Box::new(self.ast_type_to_ir(inner))),
            Type::MutRef { inner, .. } => IrType::MutPointer(Box::new(self.ast_type_to_ir(inner))),
            Type::Tuple { types, .. } => {
                let t: Vec<IrType> = types.iter().map(|t| self.ast_type_to_ir(t)).collect();
                if t.len() == 1 {
                    t.into_iter().next().unwrap()
                } else {
                    IrType::Named("tuple".to_string())
                }
            }
            Type::Function { .. } => IrType::Named("fn".to_string()),
            Type::Infer => IrType::Infer,
        }
    }

    fn ir_type_name(&self, typ: &IrType) -> String {
        match typ {
            IrType::F32 => "f32".to_string(),
            IrType::F64 => "f64".to_string(),
            IrType::U8 => "u8".to_string(),
            IrType::U16 => "u16".to_string(),
            IrType::U32 => "u32".to_string(),
            IrType::U64 => "u64".to_string(),
            IrType::I8 => "i8".to_string(),
            IrType::I16 => "i16".to_string(),
            IrType::I32 => "i32".to_string(),
            IrType::I64 => "i64".to_string(),
            IrType::Bool => "bool".to_string(),
            IrType::Named(s) => s.clone(),
            IrType::Pointer(inner) => format!("&{}", self.ir_type_name(inner)),
            IrType::MutPointer(inner) => format!("&mut {}", self.ir_type_name(inner)),
            IrType::Tensor(elem, dims) => {
                let d: Vec<String> = dims.iter().map(|d| d.to_string()).collect();
                format!("tensor<{}, [{}]>", self.ir_type_name(elem), d.join(", "))
            }
            IrType::Struct(s) => s.clone(),
            IrType::Array(elem, n) => format!("[{}; {}]", self.ir_type_name(elem), n),
            IrType::Str => "string".to_string(),
            IrType::Void => "void".to_string(),
            IrType::Infer => "_".to_string(),
        }
    }
}

fn is_tensor_call(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { callee, .. }
        if matches!(callee.as_ref(), Expr::Ident(id) if id.name == "tensor"))
}
