use crate::ast::MemoryRegion;

#[derive(Debug, Clone, PartialEq)]
pub enum IrType {
    Void,
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Pointer(Box<IrType>),
    MutPointer(Box<IrType>),
    Array(Box<IrType>, usize),
    Str,
    Struct(String),
    Tensor(Box<IrType>, Vec<usize>),
    Named(String),
    Infer,
}

impl IrType {
    pub fn size_of(&self) -> usize {
        match self {
            IrType::Void => 0,
            IrType::Bool => 1,
            IrType::I8 | IrType::U8 => 1,
            IrType::I16 | IrType::U16 => 2,
            IrType::I32 | IrType::U32 | IrType::F32 => 4,
            IrType::I64 | IrType::U64 | IrType::F64 => 8,
            IrType::Pointer(_) | IrType::MutPointer(_) => 4,
            IrType::Array(elem, n) => elem.size_of() * n,
            IrType::Tensor(elem, dims) => elem.size_of() * dims.iter().product::<usize>(),
            IrType::Named(_) | IrType::Struct(_) | IrType::Str | IrType::Infer => 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum IrBinOp {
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
    Shl,
    Shr,
}

#[derive(Debug, Clone)]
pub enum IrUnOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Debug, Clone)]
pub enum IrExpr {
    ConstInt(i64, IrType),
    ConstFloat(f64, IrType),
    ConstBool(bool),
    ConstString(String),
    Var(String, IrType),
    Binary(IrBinOp, Box<IrExpr>, Box<IrExpr>, IrType),
    Unary(IrUnOp, Box<IrExpr>, IrType),
    Load(Box<IrExpr>),
    AddrOf(Box<IrExpr>),
    Borrow(Box<IrExpr>, bool), // true = mutable borrow
    Deref(Box<IrExpr>),
    Field(Box<IrExpr>, String, IrType),
    Index(Box<IrExpr>, Vec<Box<IrExpr>>, IrType),
    Call(String, Vec<IrExpr>, IrType),
    MethodCall(Box<IrExpr>, String, Vec<IrExpr>, IrType),
    Cast(Box<IrExpr>, IrType),
    TensorInit(Vec<IrExpr>, IrType),
    StructInit(String, Vec<(String, IrExpr)>, IrType),
    SizeOf(IrType),
    Match(Box<IrExpr>, Vec<IrArm>),
}

#[derive(Debug, Clone)]
pub struct IrArm {
    pub pattern: crate::ast::Pattern,
    pub body: IrExpr,
}

#[derive(Debug, Clone)]
pub enum IrStmt {
    VarDecl(String, IrType, Option<IrExpr>, bool, bool, MemoryRegion),
    Assign(IrExpr, IrExpr),
    Expr(IrExpr),
    If(IrExpr, Vec<IrStmt>, Vec<IrStmt>),
    Loop(String, Vec<IrStmt>),
    Break(Option<String>),
    Continue(Option<String>),
    Return(Option<IrExpr>),
    Block(Vec<IrStmt>),
    Wait(u64, u64),
    Reward(IrExpr, IrExpr, IrExpr),
    Punish(IrExpr, IrExpr, IrExpr),
    MutateLifecycle(IrExpr, IrExpr),
    Run(String, Vec<IrExpr>),
    Nop,
}

#[derive(Debug, Clone)]
pub struct IrParam {
    pub name: String,
    pub typ: IrType,
    pub memory_region: MemoryRegion,
}

#[derive(Debug, Clone)]
pub struct IrFunction {
    pub name: String,
    pub params: Vec<IrParam>,
    pub body: Vec<IrStmt>,
    pub return_type: IrType,
    pub is_task: bool,
}

#[derive(Debug, Clone)]
pub struct IrGlobal {
    pub name: String,
    pub typ: IrType,
    pub is_plastic: bool,
    pub memory_region: MemoryRegion,
    pub init: Option<IrExpr>,
    pub is_constant: bool,
}

#[derive(Debug, Clone)]
pub struct IrField {
    pub name: String,
    pub typ: IrType,
    pub is_plastic: bool,
}

#[derive(Debug, Clone)]
pub struct IrStructType {
    pub name: String,
    pub fields: Vec<IrField>,
}

#[derive(Debug, Clone)]
pub struct IrModule {
    pub name: String,
    pub struct_types: Vec<IrStructType>,
    pub globals: Vec<IrGlobal>,
    pub functions: Vec<IrFunction>,
}
