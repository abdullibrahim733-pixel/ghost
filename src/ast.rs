use crate::tokenizer::Span;

// ─── Identifiers ───

#[derive(Debug, Clone, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

// ─── Types ───

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// f32, u8, i32, etc.
    Primitive(PrimitiveType),
    /// tensor<T, [dims...]>
    Tensor {
        elem: Box<Type>,
        dims: Vec<i64>, // compile-time known dimensions
        span: Span,
    },
    /// Pin<Port, N, Mode>
    Pin {
        port: Box<Type>,
        num: i64,
        mode: Box<Type>,
        span: Span,
    },
    /// Named type (user struct or built-in like `Model`)
    Named(Ident),
    /// Reference type &T
    Ref { inner: Box<Type>, span: Span },
    /// Mutable reference type &mut T
    MutRef { inner: Box<Type>, span: Span },
    /// Tuple type (A, B)
    Tuple { types: Vec<Type>, span: Span },
    /// Function type (A, B) -> C
    Function {
        params: Vec<Type>,
        ret: Box<Type>,
        span: Span,
    },
    /// Placeholder for inference
    Infer,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PrimitiveType {
    F32,
    F64,
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    Bool,
    Unit,
}

// ─── Memory region ───

#[derive(Debug, Clone, PartialEq)]
pub enum MemoryRegion {
    Sram,
    Psram,
    Flash,
    Heap,
    Arena(String),
    None,
}

// ─── Attributes ───

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub name: Ident,
    pub args: Vec<AttrArg>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttrArg {
    KeyValue { key: Ident, value: AttrValue },
    Positional(AttrValue),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttrValue {
    String(String),
    Int(i64),
    Float(f64),
    Ident(Ident),
}

// ─── Expressions ───

#[derive(Debug, Clone, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Integer literal
    IntLit(i64, Span),
    /// Float literal
    FloatLit(f64, Span),
    /// String literal
    StringLit(String, Span),
    /// Bool literal
    BoolLit(bool, Span),
    /// Identifier
    Ident(Ident),
    /// Binary operation
    BinOp {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    /// Unary operation
    UnOp {
        op: UnOp,
        expr: Box<Expr>,
        span: Span,
    },
    /// Function call: foo(args)
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    /// Method call: obj.method(args)
    MethodCall {
        receiver: Box<Expr>,
        method: Ident,
        args: Vec<Expr>,
        span: Span,
    },
    /// Field access: obj.field
    FieldAccess {
        receiver: Box<Expr>,
        field: Ident,
        span: Span,
    },
    /// Tensor index: tensor[0, 1]
    Index {
        target: Box<Expr>,
        indices: Vec<Box<Expr>>,
        span: Span,
    },
    /// Block expression
    Block { stmts: Vec<Stmt>, span: Span },
    /// If expression
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        elifs: Vec<(Expr, Expr)>,
        else_: Option<Box<Expr>>,
        span: Span,
    },
    /// Type annotation: expr : Type
    Annotated {
        expr: Box<Expr>,
        typ: Type,
        span: Span,
    },
    /// Match expression (placeholder)
    Match {
        expr: Box<Expr>,
        arms: Vec<MatchArm>,
        span: Span,
    },
    /// Generic type constructor: Pin<GPIO2, Output>
    GenericType {
        name: Ident,
        args: Vec<Expr>,
        span: Span,
    },
    /// Borrow expression: &expr or &mut expr
    Borrow {
        target: Box<Expr>,
        mutable: bool,
        span: Span,
    },
    /// Dereference expression: *expr
    Deref { target: Box<Expr>, span: Span },
    /// Error recovery
    Error(Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Box<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Wild,
    Lit(i64),
    Ident(Ident),
    Tuple(Vec<Pattern>),
}

// ─── Statements ───

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// Variable declaration: let x = expr or let x: Type = expr
    Let {
        name: Ident,
        typ: Option<Type>,
        init: Option<Box<Expr>>,
        region: MemoryRegion,
        mutable: bool,
        plastic: bool,
        span: Span,
    },
    /// Assignment: x = expr
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
        span: Span,
    },
    /// Expression statement
    Expr(Box<Expr>),
    /// Wait statement: wait expr
    Wait { expr: Box<Expr>, span: Span },
    /// Reward statement: reward X matching_pathways_for Y by Z
    Reward {
        target: Box<Expr>,
        activation: Box<Expr>,
        amount: Box<Expr>,
        span: Span,
    },
    /// Punish statement: punish X matching_pathways_for Y by Z
    Punish {
        target: Box<Expr>,
        activation: Box<Expr>,
        amount: Box<Expr>,
        span: Span,
    },
    /// Mutate lifecycle: plastic_brain.mutate_lifecycle(threshold: 0.02)
    MutateLifecycle {
        target: Box<Expr>,
        threshold: Box<Expr>,
        span: Span,
    },
    /// If statement
    If {
        cond: Box<Expr>,
        then: Vec<Stmt>,
        elifs: Vec<(Expr, Vec<Stmt>)>,
        else_: Option<Vec<Stmt>>,
        span: Span,
    },
    /// Loop statement
    Loop { body: Vec<Stmt>, span: Span },
    /// Block
    Block { stmts: Vec<Stmt>, span: Span },
    /// Break
    Break(Span),
    /// Continue
    Continue(Span),
    /// Return
    Return {
        value: Option<Box<Expr>>,
        span: Span,
    },
    /// Run (spawn async task): run task_name(args)
    Run { task: Box<Expr>, span: Span },
}

// ─── Declarations ───

#[derive(Debug, Clone, PartialEq)]
pub enum Decl {
    /// Structure definition
    Struct {
        name: Ident,
        fields: Vec<StructField>,
        span: Span,
    },
    /// Async task definition
    AsyncTask {
        name: Ident,
        params: Vec<Param>,
        body: Vec<Stmt>,
        span: Span,
    },
    /// Static declaration (model, const)
    Static {
        name: Ident,
        typ: Option<Type>,
        init: Option<Box<Expr>>,
        attributes: Vec<Attribute>,
        span: Span,
    },
    /// Global variable declaration
    GlobalLet {
        name: Ident,
        typ: Option<Type>,
        init: Option<Box<Expr>>,
        mutable: bool,
        span: Span,
    },
    /// Arena declaration: arena name(size)
    Arena {
        name: Ident,
        size: i64,
        region: MemoryRegion,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructField {
    pub name: Ident,
    pub typ: Option<Type>,
    pub default: Option<Box<Expr>>,
    pub mutable: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: Ident,
    pub typ: Option<Type>,
    pub region: MemoryRegion,
    pub span: Span,
}

// ─── Imports ───

#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub path: Vec<Ident>,
    pub span: Span,
}

// ─── Top-level program ───

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub imports: Vec<Import>,
    pub decls: Vec<Decl>,
    pub span: Span,
}
