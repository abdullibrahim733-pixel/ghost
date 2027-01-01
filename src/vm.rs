use crate::ast::Pattern;
use crate::ir::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static VERBOSE: AtomicBool = AtomicBool::new(false);

pub fn set_verbose(v: bool) {
    VERBOSE.store(v, Ordering::SeqCst);
}

fn verbose() -> bool {
    VERBOSE.load(Ordering::SeqCst)
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Tensor(Vec<f64>, Vec<usize>),
    Struct(HashMap<String, Value>),
    Void,
}

impl Value {
    fn as_float(&self) -> f64 {
        match self {
            Value::Int(n) => *n as f64,
            Value::Float(f) => *f,
            Value::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 0.0,
        }
    }

    fn as_int(&self) -> i64 {
        match self {
            Value::Int(n) => *n,
            Value::Float(f) => *f as i64,
            Value::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    pub fn to_display(&self) -> String {
        match self {
            Value::Int(n) => n.to_string(),
            Value::Float(f) => format!("{:.6}", f),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::Tensor(data, shape) => {
                let d: Vec<String> = data.iter().map(|v| format!("{:.4}", v)).collect();
                format!("tensor<f32, [{:?}]> = [{}]", shape, d.join(", "))
            }
            Value::Struct(fields) => {
                let f: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v.to_display()))
                    .collect();
                format!("{{ {} }}", f.join(", "))
            }
            Value::Void => "void".to_string(),
        }
    }
}

pub struct Vm {
    globals: HashMap<String, Value>,
    functions: HashMap<String, IrFunction>,
    struct_types: HashMap<String, IrStructType>,
    call_stack: Vec<Frame>,
    plasticity_step: usize,
    builtins: HashMap<String, BuiltinFn>,
    /// This program's learner: a `ghost_brain` owned by the C library.
    /// All zeros means not initialised.
    brain: Box<[u64]>,
}

#[allow(dead_code)]
struct Frame {
    locals: HashMap<String, Value>,
    function: String,
    return_value: Option<Value>,
}

type BuiltinFn = fn(&[Value]) -> Value;

impl Vm {
    pub fn new() -> Self {
        let mut builtins: HashMap<String, BuiltinFn> = HashMap::new();
        builtins.insert("print".to_string(), |args| {
            for a in args {
                print!("{}", a.to_display());
            }
            Value::Void
        });
        builtins.insert("println".to_string(), |args| {
            for a in args {
                print!("{}", a.to_display());
            }
            println!();
            Value::Void
        });
        builtins.insert("read_line".to_string(), |_args| {
            let mut s = String::new();
            std::io::stdin().read_line(&mut s).ok();
            Value::String(s.trim().to_string())
        });
        builtins.insert("random".to_string(), |_args| Value::Float(rand()));
        builtins.insert("random_int".to_string(), |args| {
            let max = args.first().map(|a| a.as_int()).unwrap_or(100);
            Value::Int((rand() * max as f64) as i64)
        });
        builtins.insert("millis".to_string(), |_args| Value::Int(0));
        builtins.insert("gpio_mode".to_string(), |args| {
            let _pin = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _mode = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            Value::Int(0)
        });
        builtins.insert("gpio_write".to_string(), |args| {
            let _pin = args.first().map(|a| a.as_int()).unwrap_or(0);
            let val = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            if verbose() {
                eprintln!("  ; gpio_write(pin={}, val={})", _pin, val);
            }
            Value::Int(0)
        });
        builtins.insert("gpio_read".to_string(), |args| {
            let _pin = args.first().map(|a| a.as_int()).unwrap_or(0);
            if verbose() {
                eprintln!("  ; gpio_read(pin={})", _pin);
            }
            Value::Int(0)
        });
        builtins.insert("i2c_init".to_string(), |args| {
            let _sda = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _scl = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            let _speed = args.get(2).map(|a| a.as_int()).unwrap_or(100000);
            if verbose() {
                eprintln!("  ; i2c_init(sda={}, scl={}, speed={})", _sda, _scl, _speed);
            }
            Value::Int(0)
        });
        builtins.insert("i2c_write".to_string(), |args| {
            let _addr = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _data = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            let _len = args.get(2).map(|a| a.as_int()).unwrap_or(1);
            if verbose() {
                eprintln!(
                    "  ; i2c_write(addr=0x{:x}, data={}, len={})",
                    _addr, _data, _len
                );
            }
            Value::Int(0)
        });
        builtins.insert("i2c_read".to_string(), |args| {
            let _addr = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _reg = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            let _len = args.get(2).map(|a| a.as_int()).unwrap_or(1);
            if verbose() {
                eprintln!(
                    "  ; i2c_read(addr=0x{:x}, reg={}, len={})",
                    _addr, _reg, _len
                );
            }
            Value::Int(0)
        });
        builtins.insert("spi_init".to_string(), |args| {
            let _sck = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _mosi = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            let _miso = args.get(2).map(|a| a.as_int()).unwrap_or(0);
            let _cs = args.get(3).map(|a| a.as_int()).unwrap_or(0);
            let _speed = args.get(4).map(|a| a.as_int()).unwrap_or(1000000);
            if verbose() {
                eprintln!(
                    "  ; spi_init(sck={}, mosi={}, miso={}, cs={}, speed={})",
                    _sck, _mosi, _miso, _cs, _speed
                );
            }
            Value::Int(0)
        });
        builtins.insert("spi_transfer".to_string(), |args| {
            let _data = args.first().map(|a| a.as_int()).unwrap_or(0);
            if verbose() {
                eprintln!("  ; spi_transfer(data=0x{:x})", _data);
            }
            Value::Int(0)
        });
        builtins.insert("uart_init".to_string(), |args| {
            let _tx = args.first().map(|a| a.as_int()).unwrap_or(0);
            let _rx = args.get(1).map(|a| a.as_int()).unwrap_or(0);
            let _baud = args.get(2).map(|a| a.as_int()).unwrap_or(115200);
            if verbose() {
                eprintln!("  ; uart_init(tx={}, rx={}, baud={})", _tx, _rx, _baud);
            }
            Value::Int(0)
        });
        builtins.insert("uart_write".to_string(), |args| {
            let _data = args.first().map(|a| a.as_int()).unwrap_or(0);
            if verbose() {
                eprintln!("  ; uart_write(0x{:x})", _data);
            }
            Value::Int(0)
        });
        builtins.insert("uart_read".to_string(), |_args| {
            if verbose() {
                eprintln!("  ; uart_read() -> -1 (no data)");
            }
            Value::Int(-1)
        });
        // No sensor on the host: a quiet input at mid-scale with a little noise.
        builtins.insert("adc_read".to_string(), |_args| {
            Value::Int(2023 + (rand() * 50.0) as i64)
        });
        builtins.insert("tensor".to_string(), |args| {
            let shape: Vec<usize> = args.iter().map(|a| a.as_int() as usize).collect();
            let total: usize = shape.iter().product();
            Value::Tensor(vec![0.0; total], shape)
        });

        Vm {
            globals: HashMap::new(),
            functions: HashMap::new(),
            struct_types: HashMap::new(),
            call_stack: Vec::new(),
            plasticity_step: 0,
            builtins,
            brain: vec![0; (unsafe { ghost_brain_size() } as usize).div_ceil(8)].into(),
        }
    }

    pub fn load_module(&mut self, module: &IrModule) {
        for st in &module.struct_types {
            self.struct_types.insert(st.name.clone(), st.clone());
        }
        for g in &module.globals {
            let init_val = g
                .init
                .as_ref()
                .map(|e| self.eval_ir_expr(e, &HashMap::new()))
                .unwrap_or(Value::Void);
            self.globals.insert(g.name.clone(), init_val);
        }
        for f in &module.functions {
            self.functions.insert(f.name.clone(), f.clone());
        }
    }

    pub fn run(&mut self, entry: &str) {
        if let Some(func) = self.functions.get(entry).cloned() {
            self.execute_function(&func, &[]);
        } else {
            eprintln!("vm: entry point '{}' not found", entry);
        }
    }

    pub fn get_var(&self, name: &str) -> Option<&Value> {
        for frame in self.call_stack.iter().rev() {
            if let Some(v) = frame.locals.get(name) {
                return Some(v);
            }
        }
        self.globals.get(name)
    }

    pub fn get_globals(&self) -> &HashMap<String, Value> {
        &self.globals
    }

    pub fn get_plasticity_step(&self) -> usize {
        self.plasticity_step
    }

    fn execute_function(&mut self, func: &IrFunction, args: &[Value]) -> Option<Value> {
        let mut frame = Frame {
            locals: HashMap::new(),
            function: func.name.clone(),
            return_value: None,
        };

        for (i, param) in func.params.iter().enumerate() {
            let val = args.get(i).cloned().unwrap_or(Value::Void);
            frame.locals.insert(param.name.clone(), val);
        }

        if verbose() {
            eprintln!("→ enter {}", func.name);
        }

        self.call_stack.push(frame);
        let cf = self.execute_stmts(&func.body);
        self.call_stack.pop();

        if verbose() {
            eprintln!("← exit {}", func.name);
        }

        match cf {
            ControlFlow::Return(val) => val,
            _ => None,
        }
    }

    fn execute_stmts(&mut self, stmts: &[IrStmt]) -> ControlFlow {
        let mut i = 0;
        while i < stmts.len() {
            let stmt = &stmts[i];
            match self.execute_stmt(stmt) {
                ControlFlow::Continue => {
                    i += 1;
                }
                cf @ (ControlFlow::Break | ControlFlow::NextIteration) => {
                    return cf;
                }
                cf @ ControlFlow::Return(_) => {
                    return cf;
                }
            }
        }
        ControlFlow::Continue
    }

    fn execute_stmt(&mut self, stmt: &IrStmt) -> ControlFlow {
        match stmt {
            IrStmt::VarDecl(name, _typ, init, _mutable, _plastic, _region) => {
                let val = init
                    .as_ref()
                    .map(|e| self.eval_ir_expr(e, &self.current_locals()))
                    .unwrap_or(Value::Void);
                self.set_local(name, val);
                ControlFlow::Continue
            }
            IrStmt::Assign(target, value) => {
                let val = self.eval_ir_expr(value, &self.current_locals());
                self.assign_to(target, val);
                ControlFlow::Continue
            }
            IrStmt::Expr(expr) => {
                let val = self.eval_ir_expr(expr, &self.current_locals());
                if verbose() && !matches!(val, Value::Void) {
                    eprintln!("  ; => {}", val.to_display());
                }
                ControlFlow::Continue
            }
            IrStmt::If(cond, then_body, else_body) => {
                let c = self.eval_ir_expr(cond, &self.current_locals());
                let truthy = c.as_float() != 0.0;
                if truthy {
                    self.execute_stmts(then_body)
                } else {
                    self.execute_stmts(else_body)
                }
            }
            IrStmt::Loop(_label, body) => {
                loop {
                    match self.execute_stmts(body) {
                        ControlFlow::Break => break,
                        ControlFlow::Return(val) => return ControlFlow::Return(val),
                        _ => {}
                    }
                }
                ControlFlow::Continue
            }
            IrStmt::Break(_) => ControlFlow::Break,
            IrStmt::Continue(_) => ControlFlow::NextIteration,
            IrStmt::Return(Some(expr)) => {
                let val = self.eval_ir_expr(expr, &self.current_locals());
                ControlFlow::Return(Some(val))
            }
            IrStmt::Return(None) => ControlFlow::Return(None),
            IrStmt::Block(stmts) => self.execute_stmts(stmts),
            IrStmt::Wait(duration, _) => {
                let ms = if *duration > 0 { *duration } else { 100 };
                std::thread::sleep(Duration::from_millis(ms));
                ControlFlow::Continue
            }
            IrStmt::Reward(target, activation, amount) => {
                let target_val = self.eval_ir_expr(target, &self.current_locals());
                let act_val = self.eval_ir_expr(activation, &self.current_locals());
                let amt_val = self.eval_ir_expr(amount, &self.current_locals());
                self.plasticity_step += 1;
                let new_val =
                    self.apply_reward(&target_val, act_val.as_float(), amt_val.as_float());
                if let Some(nv) = new_val {
                    self.assign_to(target, nv);
                }
                ControlFlow::Continue
            }
            IrStmt::Punish(target, activation, amount) => {
                let target_val = self.eval_ir_expr(target, &self.current_locals());
                let act_val = self.eval_ir_expr(activation, &self.current_locals());
                let amt_val = self.eval_ir_expr(amount, &self.current_locals());
                self.plasticity_step += 1;
                let new_val =
                    self.apply_punish(&target_val, act_val.as_float(), amt_val.as_float());
                if let Some(nv) = new_val {
                    self.assign_to(target, nv);
                }
                ControlFlow::Continue
            }
            IrStmt::MutateLifecycle(target, threshold) => {
                let target_val = self.eval_ir_expr(target, &self.current_locals());
                let th_val = self.eval_ir_expr(threshold, &self.current_locals());
                self.plasticity_step += 1;
                let new_val = self.apply_mutate(&target_val, th_val.as_float());
                if let Some(nv) = new_val {
                    self.assign_to(target, nv);
                }
                ControlFlow::Continue
            }
            IrStmt::Run(name, args) => {
                let arg_vals: Vec<Value> = args
                    .iter()
                    .map(|a| self.eval_ir_expr(a, &self.current_locals()))
                    .collect();
                if let Some(func) = self.functions.get(name).cloned() {
                    self.execute_function(&func, &arg_vals);
                } else {
                    eprintln!("vm: task '{}' not found", name);
                }
                ControlFlow::Continue
            }
            IrStmt::Nop => ControlFlow::Continue,
        }
    }

    fn eval_ir_expr(&mut self, expr: &IrExpr, locals: &HashMap<String, Value>) -> Value {
        match expr {
            IrExpr::ConstInt(n, _) => Value::Int(*n),
            IrExpr::ConstFloat(n, _) => Value::Float(*n),
            IrExpr::ConstBool(b) => Value::Bool(*b),
            IrExpr::ConstString(s) => Value::String(s.clone()),
            IrExpr::Var(name, _) => {
                if let Some(val) = locals.get(name) {
                    return val.clone();
                }
                if let Some(val) = self.get_var(name) {
                    return val.clone();
                }
                eprintln!("vm: undefined variable '{}'", name);
                Value::Void
            }
            IrExpr::Binary(op, left, right, _) => {
                let l = self.eval_ir_expr(left, locals);
                let r = self.eval_ir_expr(right, locals);
                eval_binary_op(op, &l, &r)
            }
            IrExpr::Unary(op, expr, _) => {
                let v = self.eval_ir_expr(expr, locals);
                eval_unary_op(op, &v)
            }
            IrExpr::Call(name, args, _) => {
                let arg_vals: Vec<Value> =
                    args.iter().map(|a| self.eval_ir_expr(a, locals)).collect();
                if let Some(result) = self.call_brain(name, &arg_vals) {
                    return Value::Int(result as i64);
                }
                if let Some(builtin) = self.builtins.get(name) {
                    return builtin(&arg_vals);
                }
                if let Some(func) = self.functions.get(name).cloned() {
                    let result = self.execute_function(&func, &arg_vals);
                    return result.unwrap_or(Value::Void);
                }
                eprintln!("vm: unknown function '{}'", name);
                Value::Void
            }
            IrExpr::MethodCall(receiver, method, args, _) => {
                let recv_val = self.eval_ir_expr(receiver, locals);
                let arg_vals: Vec<Value> =
                    args.iter().map(|a| self.eval_ir_expr(a, locals)).collect();
                self.eval_method(&recv_val, method, &arg_vals)
            }
            IrExpr::Field(recv, name, _) => {
                let recv_val = self.eval_ir_expr(recv, locals);
                match &recv_val {
                    Value::Struct(fields) => fields.get(name).cloned().unwrap_or(Value::Void),
                    _ => {
                        eprintln!("vm: field access on non-struct");
                        Value::Void
                    }
                }
            }
            IrExpr::Index(target, indices, _) => {
                let target_val = self.eval_ir_expr(target, locals);
                match target_val {
                    Value::Tensor(data, shape) => {
                        let idxs: Vec<usize> = indices
                            .iter()
                            .map(|i| self.eval_ir_expr(i, locals).as_int() as usize)
                            .collect();
                        let flat_idx = flatten_index(&idxs, &shape);
                        let val = data.get(flat_idx).copied().unwrap_or(0.0);
                        Value::Float(val)
                    }
                    _ => Value::Void,
                }
            }
            IrExpr::TensorInit(vals, _typ) => {
                let data: Vec<f64> = vals
                    .iter()
                    .map(|v| self.eval_ir_expr(v, locals).as_float())
                    .collect();
                let shape = vec![data.len()];
                Value::Tensor(data, shape)
            }
            IrExpr::Load(ptr) => {
                let ptr_val = self.eval_ir_expr(ptr, locals);
                ptr_val
            }
            IrExpr::Borrow(expr, _) => {
                // Borrow evaluates to the value of the borrowed expression
                self.eval_ir_expr(expr, locals)
            }
            IrExpr::Deref(expr) => {
                // Deref evaluates to the value of the inner expression
                self.eval_ir_expr(expr, locals)
            }
            IrExpr::AddrOf(expr) => self.eval_ir_expr(expr, locals),
            IrExpr::Cast(expr, _typ) => self.eval_ir_expr(expr, locals),
            IrExpr::StructInit(_name, fields, _) => {
                let mut map = HashMap::new();
                for (fname, fexpr) in fields {
                    map.insert(fname.clone(), self.eval_ir_expr(fexpr, locals));
                }
                Value::Struct(map)
            }
            IrExpr::Match(disc, arms) => {
                let disc_val = self.eval_ir_expr(disc, locals);
                let mut matched = false;
                let mut result = Value::Void;
                for arm in arms {
                    let pat_match = match &arm.pattern {
                        Pattern::Lit(val) => disc_val.as_int() == *val,
                        Pattern::Wild => true,
                        Pattern::Ident(_id) => {
                            // Bind: we don't have a way to thread bindings through eval_ir_expr,
                            // so just match and evaluate the body
                            true
                        }
                        Pattern::Tuple(_) => false,
                    };
                    if pat_match {
                        result = self.eval_ir_expr(&arm.body, locals);
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    eprintln!("vm: non-exhaustive match pattern");
                }
                result
            }
            IrExpr::SizeOf(_) => Value::Int(0),
        }
    }

    /// The same C library that runs on the boards. Arguments out of i32 range
    /// become i32::MIN, which the library rejects.
    fn call_brain(&mut self, name: &str, args: &[Value]) -> Option<i32> {
        let brain = self.brain.as_mut_ptr().cast();
        let (first, second) = (brain_arg(args, 0), brain_arg(args, 1));
        // SAFETY: `brain` points to ghost_brain_size() initialised, 8-byte
        // aligned bytes that only this VM uses.
        unsafe {
            Some(match name {
                "brain_init" => ghost_brain_init(brain, first, second),
                "brain_sample" => ghost_brain_sample(brain, first),
                "brain_act" => ghost_brain_act(brain),
                "brain_predict" => ghost_brain_predict(brain),
                "brain_reward" => ghost_brain_reward(brain, first),
                _ => return None,
            })
        }
    }

    fn eval_method(&self, receiver: &Value, method: &str, _args: &[Value]) -> Value {
        if let Value::Tensor(data, shape) = receiver {
            match method {
                "print" | "show" => {
                    println!("Tensor{:?}: {:?}", shape, data);
                    Value::Void
                }
                "shape" => {
                    Value::Tensor(shape.iter().map(|s| *s as f64).collect(), vec![shape.len()])
                }
                "sum" => Value::Float(data.iter().sum()),
                "mean" => {
                    let s: f64 = data.iter().sum();
                    Value::Float(s / data.len() as f64)
                }
                _ => Value::Void,
            }
        } else {
            match method {
                "print" | "show" => {
                    println!("{}", receiver.to_display());
                    Value::Void
                }
                _ => Value::Void,
            }
        }
    }

    fn set_local(&mut self, name: &str, value: Value) {
        if let Some(frame) = self.call_stack.last_mut() {
            frame.locals.insert(name.to_string(), value);
        } else {
            self.globals.insert(name.to_string(), value);
        }
    }

    fn assign_to(&mut self, target: &IrExpr, value: Value) {
        match target {
            IrExpr::Var(name, _) => {
                for frame in self.call_stack.iter_mut().rev() {
                    if frame.locals.contains_key(name) {
                        frame.locals.insert(name.clone(), value);
                        return;
                    }
                }
                self.globals.insert(name.clone(), value);
            }
            IrExpr::Field(recv, fname, _) => {
                let recv_val = self.eval_ir_expr(recv, &self.current_locals());
                if let Value::Struct(mut fields) = recv_val {
                    fields.insert(fname.clone(), value);
                }
            }
            IrExpr::Index(target, indices, _) => {
                let target_val = self.eval_ir_expr(target, &self.current_locals());
                if let Value::Tensor(mut data, shape) = target_val {
                    let idxs: Vec<usize> = indices
                        .iter()
                        .map(|i| self.eval_ir_expr(i, &self.current_locals()).as_int() as usize)
                        .collect();
                    let flat_idx = flatten_index(&idxs, &shape);
                    if flat_idx < data.len() {
                        data[flat_idx] = value.as_float();
                    }
                }
            }
            _ => {}
        }
    }

    fn current_locals(&self) -> HashMap<String, Value> {
        self.call_stack
            .last()
            .map(|f| f.locals.clone())
            .unwrap_or_default()
    }

    fn apply_reward(&mut self, target: &Value, _activation: f64, amount: f64) -> Option<Value> {
        match target {
            Value::Tensor(data, shape) => {
                let lr = 0.001_f64;
                let step = self.plasticity_step;
                let new_data: Vec<f64> = data.iter().map(|w| w + lr * amount).collect();
                let before: f64 = data.iter().sum();
                let after: f64 = new_data.iter().sum();
                eprintln!(
                    "[plasticity step {}] reward → tensor{:?} weight sum: {:.6} → {:.6} (Δ{:.6})",
                    step,
                    shape,
                    before,
                    after,
                    after - before
                );
                Some(Value::Tensor(new_data, shape.clone()))
            }
            _ => {
                eprintln!("[plasticity] reward on non-tensor");
                None
            }
        }
    }

    fn apply_punish(&mut self, target: &Value, _activation: f64, amount: f64) -> Option<Value> {
        match target {
            Value::Tensor(data, shape) => {
                let lr = 0.001_f64;
                let step = self.plasticity_step;
                let new_data: Vec<f64> = data.iter().map(|w| w - lr * amount).collect();
                let before: f64 = data.iter().sum();
                let after: f64 = new_data.iter().sum();
                eprintln!(
                    "[plasticity step {}] punish → tensor{:?} weight sum: {:.6} → {:.6} (Δ{:.6})",
                    step,
                    shape,
                    before,
                    after,
                    after - before
                );
                Some(Value::Tensor(new_data, shape.clone()))
            }
            _ => None,
        }
    }

    fn apply_mutate(&mut self, target: &Value, threshold: f64) -> Option<Value> {
        match target {
            Value::Tensor(data, shape) => {
                let step = self.plasticity_step;
                let total = data.len();
                let pruned = data.iter().filter(|w| w.abs() < threshold).count();
                let new_data: Vec<f64> = data
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        if w.abs() < threshold {
                            (i % 100) as f64 / 100.0
                        } else {
                            *w
                        }
                    })
                    .collect();
                eprintln!("[plasticity step {}] mutate lifecycle → tensor{:?} (threshold={}) pruned {}/{} weights, reinitialized",
                    step, shape, threshold, pruned, total);
                Some(Value::Tensor(new_data, shape.clone()))
            }
            _ => None,
        }
    }
}

#[derive(Debug)]
enum ControlFlow {
    NextIteration,
    Continue,
    Break,
    Return(Option<Value>),
}

fn eval_binary_op(op: &IrBinOp, left: &Value, right: &Value) -> Value {
    let both_int = matches!(left, Value::Int(_)) && matches!(right, Value::Int(_));
    match op {
        IrBinOp::Add => {
            if both_int {
                Value::Int(left.as_int() + right.as_int())
            } else {
                Value::Float(left.as_float() + right.as_float())
            }
        }
        IrBinOp::Sub => {
            if both_int {
                Value::Int(left.as_int() - right.as_int())
            } else {
                Value::Float(left.as_float() - right.as_float())
            }
        }
        IrBinOp::Mul => {
            if both_int {
                Value::Int(left.as_int() * right.as_int())
            } else {
                Value::Float(left.as_float() * right.as_float())
            }
        }
        IrBinOp::Div => {
            if both_int {
                Value::Int(left.as_int() / right.as_int().max(1))
            } else {
                Value::Float(left.as_float() / right.as_float().max(0.0001))
            }
        }
        IrBinOp::Mod => Value::Int(left.as_int() % right.as_int()),
        IrBinOp::Eq => Value::Bool((left.as_float() - right.as_float()).abs() < 1e-9),
        IrBinOp::Ne => Value::Bool((left.as_float() - right.as_float()).abs() >= 1e-9),
        IrBinOp::Lt => Value::Bool(left.as_float() < right.as_float()),
        IrBinOp::Le => Value::Bool(left.as_float() <= right.as_float()),
        IrBinOp::Gt => Value::Bool(left.as_float() > right.as_float()),
        IrBinOp::Ge => Value::Bool(left.as_float() >= right.as_float()),
        IrBinOp::And => Value::Bool(left.as_float() != 0.0 && right.as_float() != 0.0),
        IrBinOp::Or => Value::Bool(left.as_float() != 0.0 || right.as_float() != 0.0),
        IrBinOp::BitAnd => Value::Int(left.as_int() & right.as_int()),
        IrBinOp::BitOr => Value::Int(left.as_int() | right.as_int()),
        IrBinOp::BitXor => Value::Int(left.as_int() ^ right.as_int()),
        IrBinOp::Shl => Value::Int(left.as_int() << right.as_int()),
        IrBinOp::Shr => Value::Int(left.as_int() >> right.as_int()),
    }
}

fn eval_unary_op(op: &IrUnOp, val: &Value) -> Value {
    match op {
        IrUnOp::Neg => match val {
            Value::Int(n) => Value::Int(n.wrapping_neg()),
            _ => Value::Float(-val.as_float()),
        },
        IrUnOp::Not => Value::Bool(val.as_float() == 0.0),
        IrUnOp::BitNot => Value::Int(!val.as_int()),
    }
}

fn flatten_index(idxs: &[usize], shape: &[usize]) -> usize {
    let mut idx = 0;
    let mut stride = 1;
    for i in (0..idxs.len()).rev() {
        idx += idxs[i] * stride;
        stride *= shape.get(i).copied().unwrap_or(1);
    }
    idx
}

extern "C" {
    fn ghost_brain_size() -> u32;
    fn ghost_brain_init(brain: *mut c_void, window: i32, actions: i32) -> i32;
    fn ghost_brain_sample(brain: *mut c_void, value: i32) -> i32;
    fn ghost_brain_act(brain: *mut c_void) -> i32;
    fn ghost_brain_predict(brain: *mut c_void) -> i32;
    fn ghost_brain_reward(brain: *mut c_void, percent: i32) -> i32;
}

fn brain_arg(args: &[Value], index: usize) -> i32 {
    args.get(index)
        .and_then(|a| i32::try_from(a.as_int()).ok())
        .unwrap_or(i32::MIN)
}

/// Uniform in [0, 1). xorshift64, seeded once per thread from the clock.
fn rand() -> f64 {
    use std::cell::Cell;
    use std::time::{SystemTime, UNIX_EPOCH};
    thread_local!(static STATE: Cell<u64> = Cell::new(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
            | 1
    ));
    STATE.with(|state| {
        let mut x = state.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        state.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}
