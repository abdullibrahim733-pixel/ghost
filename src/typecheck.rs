use std::collections::HashMap;
use crate::ast::*;
use crate::ir::IrType;
use crate::tokenizer::Span;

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
pub struct SymbolTable {
    pub structs: HashMap<String, StructInfo>,
    pub tasks: HashMap<String, FnInfo>,
    pub globals: HashMap<String, VarInfo>,
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            structs: HashMap::new(),
            tasks: HashMap::new(),
            globals: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeChecker {
    errors: Vec<String>,
}

impl TypeChecker {
    pub fn new() -> Self {
        TypeChecker { errors: Vec::new() }
    }

    pub fn check(&mut self, program: &Program) -> Result<SymbolTable, Vec<String>> {
        let mut symbols = SymbolTable::new();

        for decl in &program.decls {
            match decl {
                Decl::Struct { name, fields, span } => {
                    self.check_struct(&mut symbols, name, fields, span);
                }
                Decl::AsyncTask { name, params, body, span } => {
                    self.check_task(&mut symbols, name, params, body, span);
                }
                Decl::Static { name, typ, init, attributes, span } => {
                    self.check_static(&mut symbols, name, typ, init, attributes, span);
                }
                Decl::GlobalLet { name, typ, init, mutable, .. } => {
                    self.check_global_let(&mut symbols, name, typ, init, *mutable);
                }
            }
        }

        if self.errors.is_empty() {
            Ok(symbols)
        } else {
            Err(self.errors.clone())
        }
    }

    fn check_struct(&mut self, symbols: &mut SymbolTable, name: &Ident, fields: &[StructField], _span: &Span) {
        let mut field_infos = Vec::new();
        for f in fields {
            let ftyp = self.resolve_type(f.typ.as_ref());
            let fname = f.name.name.clone();
            field_infos.push(StructFieldInfo {
                name: fname,
                typ: ftyp,
                mutable: f.mutable,
                has_default: f.default.is_some(),
            });
        }
        symbols.structs.insert(name.name.clone(), StructInfo {
            fields: field_infos,
            span: _span.clone(),
        });
    }

    fn check_task(&mut self, symbols: &mut SymbolTable, name: &Ident, params: &[Param], _body: &[Stmt], _span: &Span) {
        let mut param_infos = Vec::new();
        for p in params {
            let ptyp = self.resolve_type(p.typ.as_ref());
            param_infos.push(ParamInfo {
                name: p.name.name.clone(),
                typ: ptyp,
                memory_region: p.region.clone(),
            });
        }

        let task_name = name.name.clone();
        if symbols.tasks.contains_key(&task_name) {
            self.errors.push(format!("duplicate task '{}'", task_name));
            return;
        }

        symbols.tasks.insert(task_name, FnInfo {
            params: param_infos,
            return_type: IrType::Void,
            is_task: true,
        });
    }

    fn check_static(&mut self, symbols: &mut SymbolTable, name: &Ident, typ: &Option<Type>, _init: &Option<Box<Expr>>, _attributes: &[Attribute], _span: &Span) {
        let styp = match typ {
            Some(t) => self.resolve_type(Some(t)),
            None => {
                self.errors.push(format!("static '{}' requires explicit type", name.name));
                IrType::Infer
            }
        };
        symbols.globals.insert(name.name.clone(), VarInfo {
            typ: styp,
            is_plastic: false,
            is_constant: true,
            memory_region: MemoryRegion::Flash,
        });
    }

    fn check_global_let(&mut self, symbols: &mut SymbolTable, name: &Ident, typ: &Option<Type>, _init: &Option<Box<Expr>>, mutable: bool) {
        let styp = self.resolve_type(typ.as_ref());
        symbols.globals.insert(name.name.clone(), VarInfo {
            typ: styp,
            is_plastic: false,
            is_constant: !mutable,
            memory_region: if mutable { MemoryRegion::Sram } else { MemoryRegion::Flash },
        });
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
                IrType::Named(format!("Pin<{}, {}>", self.ir_type_name(&p), self.ir_type_name(&m)))
            }
            Type::Named(ident) => {
                IrType::Named(ident.name.clone())
            }
            Type::Ref { inner, .. } => {
                IrType::Pointer(Box::new(self.ast_type_to_ir(inner)))
            }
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
