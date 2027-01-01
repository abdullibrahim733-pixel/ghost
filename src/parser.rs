use crate::ast::*;
use crate::tokenizer::{tokenize, Span, Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    errors: Vec<String>,
}

macro_rules! span_between {
    ($self:expr, $start:expr) => {{
        let s = &$self.tokens[$start];
        let e = if $self.pos > 0 && $self.pos <= $self.tokens.len() {
            &$self.tokens[$self.pos - 1]
        } else {
            s
        };
        Span::new(s.span.start, e.span.end, s.span.line, s.span.col)
    }};
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            errors: Vec::new(),
        }
    }

    pub fn parse(source: &str) -> Result<Program, Vec<String>> {
        let tokens = tokenize(source);
        let mut parser = Parser::new(tokens);
        let program = parser.parse_program();
        if parser.errors.is_empty() {
            Ok(program)
        } else {
            Err(parser.errors)
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|t| &t.kind)
    }

    fn advance(&mut self) -> Option<&Token> {
        let tok = self.tokens.get(self.pos)?;
        self.pos += 1;
        Some(tok)
    }

    fn expect(&mut self, kind: TokenKind) -> Result<&Token, String> {
        let tok = self
            .advance()
            .ok_or_else(|| format!("expected {}, got EOF", kind))?;
        if tok.kind == kind {
            Ok(tok)
        } else {
            Err(format!(
                "expected {}, got {} at line {}:{}",
                kind, tok.kind, tok.span.line, tok.span.col
            ))
        }
    }

    fn expect_ident(&mut self) -> Result<Ident, String> {
        let tok = self.advance().ok_or("expected identifier, got EOF")?;
        match &tok.kind {
            TokenKind::Ident(name) => Ok(Ident {
                name: name.clone(),
                span: tok.span.clone(),
            }),
            _ => Err(format!(
                "expected identifier, got {} at line {}:{}",
                tok.kind, tok.span.line, tok.span.col
            )),
        }
    }

    fn skip_newlines(&mut self) {
        loop {
            match self.peek_kind() {
                Some(&TokenKind::Newline) | Some(&TokenKind::Dedent) => {
                    self.advance();
                }
                _ => break,
            }
        }
    }

    fn consume_newline(&mut self) {
        if self.peek_kind() == Some(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn expect_newline(&mut self) -> Result<(), String> {
        match self.peek_kind() {
            Some(&TokenKind::Newline) => {
                self.advance();
                Ok(())
            }
            Some(&TokenKind::Eof) => Ok(()),
            Some(&TokenKind::Dedent) => {
                self.advance();
                Ok(())
            }
            _ => {
                // Accept non-newline if we're past an indented block (dedent already consumed)
                // The expression parser already validates the expression; this is
                // just checking we're at a statement boundary.
                Ok(())
            }
        }
    }

    fn matched_ident(&self, expected: &str) -> bool {
        match self.peek_kind() {
            Some(&TokenKind::Ident(ref s)) => s == expected,
            _ => false,
        }
    }

    fn parse_indent(&mut self) -> Result<(), String> {
        self.consume_newline();
        match self.peek_kind() {
            Some(&TokenKind::Indent) => {
                self.advance();
                Ok(())
            }
            Some(&TokenKind::Dedent) => Ok(()),
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "expected indented block, got {} at line {}:{}",
                    tok.kind, tok.span.line, tok.span.col
                ))
            }
        }
    }

    fn parse_dedent(&mut self) {
        if self.peek_kind() == Some(&TokenKind::Dedent) {
            self.advance();
        }
    }

    // ── Program ──

    fn parse_program(&mut self) -> Program {
        let start = self.pos;
        let mut imports = Vec::new();
        let mut decls = Vec::new();

        self.skip_newlines();

        while self.peek_kind() != Some(&TokenKind::Eof) {
            if self.peek_kind() == Some(&TokenKind::Pull) {
                match self.parse_import() {
                    Ok(imp) => imports.push(imp),
                    Err(e) => self.errors.push(e),
                }
                self.skip_newlines();
                continue;
            }

            if self.peek_kind() == Some(&TokenKind::Let)
                || self.peek_kind() == Some(&TokenKind::Changeable)
            {
                match self.parse_global_let() {
                    Ok(d) => decls.push(d),
                    Err(e) => self.errors.push(e),
                }
                self.skip_newlines();
                continue;
            }

            match self.parse_decl() {
                Ok(decl) => decls.push(decl),
                Err(e) => {
                    self.errors.push(e);
                    while self.peek_kind() != Some(&TokenKind::Newline)
                        && self.peek_kind() != Some(&TokenKind::Eof)
                    {
                        self.advance();
                    }
                    self.consume_newline();
                }
            }
            self.skip_newlines();
        }

        Program {
            imports,
            decls,
            span: span_between!(self, start),
        }
    }

    // ── Imports ──

    fn parse_import(&mut self) -> Result<Import, String> {
        let start = self.pos;
        self.expect(TokenKind::Pull)?;
        let mut path = vec![self.expect_ident()?];
        while self.peek_kind() == Some(&TokenKind::Dot) {
            self.advance();
            path.push(self.expect_ident()?);
        }
        self.expect_newline()?;
        Ok(Import {
            path,
            span: span_between!(self, start),
        })
    }

    // ── Declarations ──

    fn parse_decl(&mut self) -> Result<Decl, String> {
        let mut attrs = Vec::new();
        while self.peek_kind() == Some(&TokenKind::Hash) {
            attrs.push(self.parse_attribute()?);
            self.consume_newline();
        }

        match self.peek_kind() {
            Some(&TokenKind::Structure) => self.parse_struct_decl(),
            Some(&TokenKind::Async) => self.parse_async_task_decl(),
            Some(&TokenKind::Arena) => self.parse_arena_decl(),
            Some(&TokenKind::Static) => {
                let mut decl = self.parse_static_decl()?;
                if let Decl::Static {
                    ref mut attributes, ..
                } = decl
                {
                    *attributes = attrs;
                }
                Ok(decl)
            }
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "expected declaration, got {} at line {}:{}",
                    tok.kind, tok.span.line, tok.span.col
                ))
            }
        }
    }

    fn parse_attribute(&mut self) -> Result<Attribute, String> {
        let start = self.pos;
        self.expect(TokenKind::Hash)?;
        self.expect(TokenKind::LBracket)?;
        let name = self.expect_ident()?;
        let mut args = Vec::new();

        if self.peek_kind() == Some(&TokenKind::LParen) {
            self.advance();
            if self.peek_kind() != Some(&TokenKind::RParen) {
                loop {
                    if matches!(self.peek_kind(), Some(&TokenKind::Ident(_))) && self.is_next_eq() {
                        let key = self.expect_ident()?;
                        self.expect(TokenKind::Equals)?;
                        let value = self.parse_attr_value()?;
                        args.push(AttrArg::KeyValue { key, value });
                    } else {
                        let value = self.parse_attr_value()?;
                        args.push(AttrArg::Positional(value));
                    }
                    if self.peek_kind() == Some(&TokenKind::Comma) {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            self.expect(TokenKind::RParen)?;
        }

        self.expect(TokenKind::RBracket)?;
        Ok(Attribute {
            name,
            args,
            span: span_between!(self, start),
        })
    }

    fn is_next_eq(&self) -> bool {
        self.tokens
            .get(self.pos + 1)
            .map(|t| t.kind == TokenKind::Equals)
            .unwrap_or(false)
    }

    fn parse_attr_value(&mut self) -> Result<AttrValue, String> {
        match self.peek_kind() {
            Some(&TokenKind::StringLit(_)) => {
                if let Some(Token {
                    kind: TokenKind::StringLit(ref s),
                    ..
                }) = self.advance()
                {
                    Ok(AttrValue::String(s.clone()))
                } else {
                    unreachable!()
                }
            }
            Some(&TokenKind::IntLit(_)) => {
                if let Some(Token {
                    kind: TokenKind::IntLit(n),
                    ..
                }) = self.advance()
                {
                    Ok(AttrValue::Int(*n))
                } else {
                    unreachable!()
                }
            }
            Some(&TokenKind::FloatLit(_)) => {
                if let Some(Token {
                    kind: TokenKind::FloatLit(n),
                    ..
                }) = self.advance()
                {
                    Ok(AttrValue::Float(*n))
                } else {
                    unreachable!()
                }
            }
            _ => {
                let ident = self.expect_ident()?;
                Ok(AttrValue::Ident(ident))
            }
        }
    }

    fn parse_global_let(&mut self) -> Result<Decl, String> {
        let start = self.pos;
        let mutable = self.peek_kind() == Some(&TokenKind::Changeable);
        if mutable {
            self.advance();
        } else {
            self.expect(TokenKind::Let)?;
        }
        let name = self.expect_ident()?;
        let mut typ = None;
        if self.peek_kind() == Some(&TokenKind::Colon) {
            self.advance();
            typ = Some(self.parse_type()?);
        }
        let mut init = None;
        if self.peek_kind() == Some(&TokenKind::Equals) {
            self.advance();
            init = Some(Box::new(self.parse_expr(0)?));
        }
        self.expect_newline()?;
        Ok(Decl::GlobalLet {
            name,
            typ,
            init,
            mutable,
            span: span_between!(self, start),
        })
    }

    fn parse_struct_decl(&mut self) -> Result<Decl, String> {
        let start = self.pos;
        self.expect(TokenKind::Structure)?;
        let name = self.expect_ident()?;
        self.expect_newline()?;
        self.parse_indent()?;

        let mut fields = Vec::new();
        while self.peek_kind() != Some(&TokenKind::Dedent)
            && self.peek_kind() != Some(&TokenKind::Eof)
        {
            let fstart = self.pos;
            let mutable = self.peek_kind() == Some(&TokenKind::Changeable);
            if mutable {
                self.advance();
            }
            let fname = self.expect_ident()?;
            let mut typ = None;
            if self.peek_kind() == Some(&TokenKind::Colon) {
                self.advance();
                typ = Some(self.parse_type()?);
            }
            let mut default = None;
            if self.peek_kind() == Some(&TokenKind::Equals) {
                self.advance();
                default = Some(Box::new(self.parse_expr(0)?));
            }
            self.expect_newline()?;
            fields.push(StructField {
                name: fname,
                typ,
                default,
                mutable,
                span: span_between!(self, fstart),
            });
            self.consume_newline();
        }
        self.parse_dedent();
        Ok(Decl::Struct {
            name,
            fields,
            span: span_between!(self, start),
        })
    }

    fn parse_async_task_decl(&mut self) -> Result<Decl, String> {
        let start = self.pos;
        self.expect(TokenKind::Async)?;
        self.expect(TokenKind::Task)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::LParen)?;
        let mut params = Vec::new();
        if self.peek_kind() != Some(&TokenKind::RParen) {
            loop {
                params.push(self.parse_param()?);
                if self.peek_kind() == Some(&TokenKind::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen)?;
        self.expect_newline()?;
        self.parse_indent()?;
        let body = self.parse_stmt_block()?;
        self.parse_dedent();
        Ok(Decl::AsyncTask {
            name,
            params,
            body,
            span: span_between!(self, start),
        })
    }

    fn parse_static_decl(&mut self) -> Result<Decl, String> {
        let start = self.pos;
        self.expect(TokenKind::Static)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        let typ = self.parse_type()?;
        self.expect(TokenKind::Equals)?;
        let init = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Decl::Static {
            name,
            typ: Some(typ),
            init: Some(Box::new(init)),
            attributes: Vec::new(),
            span: span_between!(self, start),
        })
    }

    fn parse_arena_decl(&mut self) -> Result<Decl, String> {
        let start = self.pos;
        self.expect(TokenKind::Arena)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::LParen)?;
        let size = match self.peek_kind() {
            Some(&TokenKind::IntLit(n)) => {
                self.advance();
                n
            }
            _ => return Err("expected arena size".to_string()),
        };
        self.expect(TokenKind::RParen)?;
        // Optional memory region: arena name(size) inside sram
        let region = if self.peek_kind() == Some(&TokenKind::Inside) {
            self.advance();
            self.parse_memory_region()?
        } else {
            MemoryRegion::Sram
        };
        self.expect_newline()?;
        Ok(Decl::Arena {
            name,
            size,
            region,
            span: span_between!(self, start),
        })
    }

    fn parse_param(&mut self) -> Result<Param, String> {
        let start = self.pos;
        let name = self.expect_ident()?;
        let mut typ = None;
        let mut region = MemoryRegion::None;
        if self.peek_kind() == Some(&TokenKind::Colon) {
            self.advance();
            typ = Some(self.parse_type()?);
        }
        if self.peek_kind() == Some(&TokenKind::Inside) {
            self.advance();
            region = self.parse_memory_region()?;
        }
        Ok(Param {
            name,
            typ,
            region,
            span: span_between!(self, start),
        })
    }

    fn parse_memory_region(&mut self) -> Result<MemoryRegion, String> {
        // Check for keywords first, then identifiers
        match self.peek_kind() {
            Some(&TokenKind::Ident(_)) => {
                let ident = self.expect_ident()?;
                match ident.name.as_str() {
                    "sram" => Ok(MemoryRegion::Sram),
                    "psram" => Ok(MemoryRegion::Psram),
                    "flash" => Ok(MemoryRegion::Flash),
                    "heap" => Ok(MemoryRegion::Heap),
                    name => {
                        // Named arena
                        Ok(MemoryRegion::Arena(name.to_string()))
                    }
                }
            }
            Some(&TokenKind::Heap) => {
                self.advance();
                Ok(MemoryRegion::Heap)
            }
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "expected memory region, got {} at line {}:{}",
                    tok.kind, tok.span.line, tok.span.col
                ))
            }
        }
    }

    // ── Statement parsing ──

    fn parse_stmt_block(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        loop {
            self.consume_newline();
            match self.peek_kind() {
                Some(&TokenKind::Dedent) | Some(&TokenKind::Eof) | None => break,
                _ => {}
            }
            match self.parse_stmt() {
                Ok(stmt) => stmts.push(stmt),
                Err(e) => {
                    self.errors.push(e);
                    while self.peek_kind() != Some(&TokenKind::Newline)
                        && self.peek_kind() != Some(&TokenKind::Dedent)
                        && self.peek_kind() != Some(&TokenKind::Eof)
                    {
                        self.advance();
                    }
                }
            }
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek_kind() {
            Some(&TokenKind::Let) | Some(&TokenKind::Changeable) => self.parse_let_stmt(),
            Some(&TokenKind::If) => self.parse_if_stmt(),
            Some(&TokenKind::Loop) => self.parse_loop_stmt(),
            Some(&TokenKind::Wait) => self.parse_wait_stmt(),
            Some(&TokenKind::Reward) => self.parse_reward_stmt(),
            Some(&TokenKind::Punish) => self.parse_punish_stmt(),
            Some(&TokenKind::Run) => self.parse_run_stmt(),
            Some(&TokenKind::MutateLifecycle) => self.parse_mutate_lifecycle_stmt(),
            Some(&TokenKind::Break) => {
                let span = self.advance().unwrap().span.clone();
                self.expect_newline()?;
                Ok(Stmt::Break(span))
            }
            Some(&TokenKind::Continue) => {
                let span = self.advance().unwrap().span.clone();
                self.expect_newline()?;
                Ok(Stmt::Continue(span))
            }
            Some(&TokenKind::Return) => {
                let start = self.pos;
                self.advance();
                let value = if self.peek_kind() != Some(&TokenKind::Newline)
                    && self.peek_kind() != Some(&TokenKind::Dedent)
                {
                    Some(Box::new(self.parse_expr(0)?))
                } else {
                    None
                };
                self.expect_newline()?;
                Ok(Stmt::Return {
                    value,
                    span: span_between!(self, start),
                })
            }
            Some(&TokenKind::Plastic) => self.parse_let_stmt(),
            _ => self.parse_expr_stmt(),
        }
    }

    fn parse_expr_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        let expr = self.parse_expr(0)?;

        // Method call: expr.method(args)
        if self.peek_kind() == Some(&TokenKind::Dot) {
            self.advance();
            let method = self.expect_ident()?;
            let args = self.parse_call_args()?;
            self.expect_newline()?;
            return Ok(Stmt::Expr(Box::new(Expr::MethodCall {
                receiver: Box::new(expr),
                method,
                args,
                span: span_between!(self, start),
            })));
        }

        // Assignment
        if self.peek_kind() == Some(&TokenKind::Equals) {
            self.advance();
            let value = self.parse_expr(0)?;
            self.expect_newline()?;
            return Ok(Stmt::Assign {
                target: Box::new(expr),
                value: Box::new(value),
                span: span_between!(self, start),
            });
        }

        self.expect_newline()?;
        Ok(Stmt::Expr(Box::new(expr)))
    }

    fn parse_let_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        let plastic = self.peek_kind() == Some(&TokenKind::Plastic);
        if plastic {
            self.advance();
        }

        let mutable = self.peek_kind() == Some(&TokenKind::Changeable);
        if mutable {
            self.advance();
        } else if !plastic {
            self.expect(TokenKind::Let)?;
        }

        let name = self.expect_ident()?;
        let mut typ = None;
        if self.peek_kind() == Some(&TokenKind::Colon) {
            self.advance();
            typ = Some(self.parse_type()?);
        }
        let mut region = MemoryRegion::None;
        if self.peek_kind() == Some(&TokenKind::Inside) {
            self.advance();
            region = self.parse_memory_region()?;
        }
        let mut init = None;
        if self.peek_kind() == Some(&TokenKind::Equals) {
            self.advance();
            init = Some(Box::new(self.parse_expr(0)?));
        }
        self.expect_newline()?;
        Ok(Stmt::Let {
            name,
            typ,
            init,
            region,
            mutable,
            plastic,
            span: span_between!(self, start),
        })
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::If)?;
        let cond = self.parse_expr(0)?;
        self.expect_newline()?;
        self.parse_indent()?;
        let then = self.parse_stmt_block()?;
        self.parse_dedent();

        let mut elifs = Vec::new();
        while self.peek_kind() == Some(&TokenKind::Elif) {
            self.advance();
            let e_cond = self.parse_expr(0)?;
            self.expect_newline()?;
            self.parse_indent()?;
            let e_body = self.parse_stmt_block()?;
            self.parse_dedent();
            elifs.push((e_cond, e_body));
        }

        let mut else_ = None;
        if self.peek_kind() == Some(&TokenKind::Else) {
            self.advance();
            self.expect_newline()?;
            self.parse_indent()?;
            let e_body = self.parse_stmt_block()?;
            self.parse_dedent();
            else_ = Some(e_body);
        }

        Ok(Stmt::If {
            cond: Box::new(cond),
            then,
            elifs,
            else_,
            span: span_between!(self, start),
        })
    }

    fn parse_loop_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::Loop)?;
        self.expect_newline()?;
        self.parse_indent()?;
        let body = self.parse_stmt_block()?;
        self.parse_dedent();
        Ok(Stmt::Loop {
            body,
            span: span_between!(self, start),
        })
    }

    fn parse_wait_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::Wait)?;
        let expr = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Stmt::Wait {
            expr: Box::new(expr),
            span: span_between!(self, start),
        })
    }

    fn parse_reward_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::Reward)?;
        let target = self.parse_expr(0)?;

        let activation = if self.matched_ident("matching_pathways_for") {
            self.advance();
            Some(self.parse_expr(0)?)
        } else {
            None
        };

        if self.matched_ident("by") {
            self.advance();
        }

        let amount = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Stmt::Reward {
            target: Box::new(target),
            activation: Box::new(activation.unwrap_or(Expr::FloatLit(1.0, Span::new(0, 0, 0, 0)))),
            amount: Box::new(amount),
            span: span_between!(self, start),
        })
    }

    fn parse_punish_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::Punish)?;
        let target = self.parse_expr(0)?;

        let activation = if self.matched_ident("matching_pathways_for") {
            self.advance();
            Some(self.parse_expr(0)?)
        } else {
            None
        };

        if self.matched_ident("by") {
            self.advance();
        }

        let amount = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Stmt::Punish {
            target: Box::new(target),
            activation: Box::new(activation.unwrap_or(Expr::FloatLit(1.0, Span::new(0, 0, 0, 0)))),
            amount: Box::new(amount),
            span: span_between!(self, start),
        })
    }

    fn parse_run_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::Run)?;
        let task = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Stmt::Run {
            task: Box::new(task),
            span: span_between!(self, start),
        })
    }

    fn parse_mutate_lifecycle_stmt(&mut self) -> Result<Stmt, String> {
        let start = self.pos;
        self.expect(TokenKind::MutateLifecycle)?;
        let target = self.parse_expr(0)?;
        if self.matched_ident("by") {
            self.advance();
        }
        let threshold = self.parse_expr(0)?;
        self.expect_newline()?;
        Ok(Stmt::MutateLifecycle {
            target: Box::new(target),
            threshold: Box::new(threshold),
            span: span_between!(self, start),
        })
    }

    // ── Expression parsing ──

    fn parse_expr(&mut self, min_prec: u8) -> Result<Expr, String> {
        let start = self.pos;
        let mut left = self.parse_primary()?;

        loop {
            let prec = self.tok_prec();
            if prec < min_prec {
                break;
            }

            let op = match self.peek_kind() {
                Some(&TokenKind::Plus) => {
                    self.advance();
                    BinOp::Add
                }
                Some(&TokenKind::Minus) => {
                    self.advance();
                    BinOp::Sub
                }
                Some(&TokenKind::Star) => {
                    self.advance();
                    BinOp::Mul
                }
                Some(&TokenKind::Slash) => {
                    self.advance();
                    BinOp::Div
                }
                Some(&TokenKind::Percent) => {
                    self.advance();
                    BinOp::Mod
                }
                Some(&TokenKind::EqEq) => {
                    self.advance();
                    BinOp::Eq
                }
                Some(&TokenKind::BangEq) => {
                    self.advance();
                    BinOp::Ne
                }
                Some(&TokenKind::Less) => {
                    self.advance();
                    BinOp::Lt
                }
                Some(&TokenKind::LessEq) => {
                    self.advance();
                    BinOp::Le
                }
                Some(&TokenKind::Greater) => {
                    self.advance();
                    BinOp::Gt
                }
                Some(&TokenKind::GreaterEq) => {
                    self.advance();
                    BinOp::Ge
                }
                Some(&TokenKind::AndAnd) => {
                    self.advance();
                    BinOp::And
                }
                Some(&TokenKind::OrOr) => {
                    self.advance();
                    BinOp::Or
                }
                Some(&TokenKind::Ampersand) => {
                    self.advance();
                    BinOp::BitAnd
                }
                Some(&TokenKind::Pipe) => {
                    self.advance();
                    BinOp::BitOr
                }
                Some(&TokenKind::Caret) => {
                    self.advance();
                    BinOp::BitXor
                }
                _ => break,
            };

            let right = self.parse_expr(prec + 1)?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: span_between!(self, start),
            };
        }

        Ok(left)
    }

    fn tok_prec(&self) -> u8 {
        match self.peek_kind() {
            Some(&TokenKind::OrOr) => 1,
            Some(&TokenKind::AndAnd) => 2,
            Some(&TokenKind::EqEq) | Some(&TokenKind::BangEq) => 3,
            Some(&TokenKind::Less)
            | Some(&TokenKind::LessEq)
            | Some(&TokenKind::Greater)
            | Some(&TokenKind::GreaterEq) => 4,
            Some(&TokenKind::Pipe) => 5,
            Some(&TokenKind::Caret) => 6,
            Some(&TokenKind::Ampersand) => 7,
            Some(&TokenKind::Plus) | Some(&TokenKind::Minus) => 8,
            Some(&TokenKind::Star) | Some(&TokenKind::Slash) | Some(&TokenKind::Percent) => 9,
            _ => 0,
        }
    }

    // ── Primary expressions ──

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let start = self.pos;
        match self.peek_kind() {
            Some(&TokenKind::IntLit(n)) => {
                self.advance();
                Ok(Expr::IntLit(n, span_between!(self, start)))
            }
            Some(&TokenKind::FloatLit(n)) => {
                self.advance();
                Ok(Expr::FloatLit(n, span_between!(self, start)))
            }
            Some(&TokenKind::StringLit(_)) => {
                if let TokenKind::StringLit(ref s) = &self.advance().unwrap().kind {
                    Ok(Expr::StringLit(s.clone(), span_between!(self, start)))
                } else {
                    unreachable!()
                }
            }
            Some(&TokenKind::True) => {
                self.advance();
                Ok(Expr::BoolLit(true, span_between!(self, start)))
            }
            Some(&TokenKind::False) => {
                self.advance();
                Ok(Expr::BoolLit(false, span_between!(self, start)))
            }
            Some(&TokenKind::Ampersand) => {
                self.advance();
                let mutable = if self.peek_kind() == Some(&TokenKind::Mut) {
                    self.advance();
                    true
                } else {
                    false
                };
                let target = self.parse_expr(10)?;
                Ok(Expr::Borrow {
                    target: Box::new(target),
                    mutable,
                    span: span_between!(self, start),
                })
            }
            Some(&TokenKind::Star) => {
                self.advance();
                let target = self.parse_expr(10)?;
                Ok(Expr::Deref {
                    target: Box::new(target),
                    span: span_between!(self, start),
                })
            }
            Some(&TokenKind::Minus) | Some(&TokenKind::Bang) | Some(&TokenKind::Tilde) => {
                let tok = self.advance().unwrap();
                let op = match tok.kind {
                    TokenKind::Minus => UnOp::Neg,
                    TokenKind::Bang => UnOp::Not,
                    _ => UnOp::BitNot,
                };
                let expr = self.parse_expr(10)?;
                Ok(Expr::UnOp {
                    op,
                    expr: Box::new(expr),
                    span: span_between!(self, start),
                })
            }
            Some(&TokenKind::LParen) => {
                self.advance();
                let expr = self.parse_expr(0)?;
                self.expect(TokenKind::RParen)?;
                Ok(expr)
            }
            Some(&TokenKind::Match) => {
                self.advance();
                let expr = self.parse_expr(0)?;
                // match uses indented block with `pattern => expr` lines
                self.expect_newline()?;
                self.parse_indent()?;
                let mut arms = Vec::new();
                loop {
                    self.consume_newline();
                    match self.peek_kind() {
                        Some(&TokenKind::Dedent) | Some(&TokenKind::Eof) | None => break,
                        _ => {}
                    }
                    let pattern = self.parse_pattern()?;
                    self.expect(TokenKind::FatArrow)?;
                    let body = self.parse_expr(0)?;
                    arms.push(MatchArm {
                        pattern,
                        body: Box::new(body),
                    });
                }
                // Consume dedent — the match body is a self-contained indented block
                self.parse_dedent();
                Ok(Expr::Match {
                    expr: Box::new(expr),
                    arms,
                    span: span_between!(self, start),
                })
            }
            Some(&TokenKind::Ident(_)) => {
                let ident = self.expect_ident()?;
                // Check for generic type args: Foo<A, B>
                if self.peek_kind() == Some(&TokenKind::Less) {
                    let less = self.pos;
                    if let Ok(generic_expr) = self.try_parse_generic(ident.clone(), start) {
                        return self.parse_postfix(generic_expr, start);
                    }
                    self.pos = less; // not a generic: `a < b` is a comparison
                }
                self.parse_postfix(Expr::Ident(ident), start)
            }
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "unexpected token {} at line {}:{}",
                    tok.kind, tok.span.line, tok.span.col
                ))
            }
        }
    }

    /// Try to parse generic args: Foo<A, B, C>
    /// Returns Ok(expr) if successful, Err if next token isn't <
    fn try_parse_generic(&mut self, name: Ident, start: usize) -> Result<Expr, String> {
        // We already checked peek_kind is Less. Try to parse angle-bracket args.
        self.advance(); // consume <
        let mut args = Vec::new();
        // Parse comma-separated list of types/expressions
        loop {
            let arg = self.parse_expr(0)?;
            args.push(arg);
            match self.peek_kind() {
                Some(&TokenKind::Comma) => {
                    self.advance();
                }
                Some(&TokenKind::Greater) => {
                    self.advance();
                    break;
                }
                _ => return Err("expected > or , in type args".to_string()),
            }
        }
        Ok(Expr::GenericType {
            name,
            args,
            span: span_between!(self, start),
        })
    }

    fn parse_postfix(&mut self, mut expr: Expr, start: usize) -> Result<Expr, String> {
        loop {
            match self.peek_kind() {
                Some(&TokenKind::ColonColon) => {
                    self.advance();
                    let method = self.expect_ident()?;
                    if self.peek_kind() == Some(&TokenKind::LParen) {
                        let args = self.parse_call_args()?;
                        expr = Expr::Call {
                            callee: Box::new(Expr::FieldAccess {
                                receiver: Box::new(expr),
                                field: method,
                                span: span_between!(self, start),
                            }),
                            args,
                            span: span_between!(self, start),
                        };
                    } else {
                        expr = Expr::FieldAccess {
                            receiver: Box::new(expr),
                            field: method,
                            span: span_between!(self, start),
                        };
                    }
                }
                Some(&TokenKind::LParen) => {
                    let args = self.parse_call_args()?;
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                        span: span_between!(self, start),
                    };
                }
                Some(&TokenKind::Dot) => {
                    self.advance();
                    let field = self.expect_ident()?;
                    if self.peek_kind() == Some(&TokenKind::LParen) {
                        let args = self.parse_call_args()?;
                        expr = Expr::MethodCall {
                            receiver: Box::new(expr),
                            method: field,
                            args,
                            span: span_between!(self, start),
                        };
                    } else {
                        expr = Expr::FieldAccess {
                            receiver: Box::new(expr),
                            field,
                            span: span_between!(self, start),
                        };
                    }
                }
                Some(&TokenKind::LBracket) => {
                    self.advance();
                    let mut indices = Vec::new();
                    loop {
                        indices.push(Box::new(self.parse_expr(0)?));
                        if self.peek_kind() == Some(&TokenKind::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(TokenKind::RBracket)?;
                    expr = Expr::Index {
                        target: Box::new(expr),
                        indices,
                        span: span_between!(self, start),
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_call_args(&mut self) -> Result<Vec<Expr>, String> {
        self.expect(TokenKind::LParen)?;
        let mut args = Vec::new();
        if self.peek_kind() != Some(&TokenKind::RParen) {
            loop {
                args.push(self.parse_expr(0)?);
                if self.peek_kind() == Some(&TokenKind::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen)?;
        Ok(args)
    }

    // ── Pattern parsing ──

    fn parse_pattern(&mut self) -> Result<Pattern, String> {
        let (kind, span_line, span_col) = match self.peek() {
            Some(tok) => (tok.kind.clone(), tok.span.line, tok.span.col),
            None => return Err("expected pattern, got EOF".to_string()),
        };
        match kind {
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(Pattern::Lit(n))
            }
            TokenKind::Ident(s) if s == "_" => {
                self.advance();
                Ok(Pattern::Wild)
            }
            TokenKind::Ident(_) => {
                let ident = self.expect_ident()?;
                Ok(Pattern::Ident(ident))
            }
            TokenKind::LParen => {
                self.advance();
                let mut patterns = vec![self.parse_pattern()?];
                while self.peek_kind() == Some(&TokenKind::Comma) {
                    self.advance();
                    patterns.push(self.parse_pattern()?);
                }
                self.expect(TokenKind::RParen)?;
                Ok(Pattern::Tuple(patterns))
            }
            _ => Err(format!(
                "expected pattern, got {} at line {}:{}",
                kind, span_line, span_col
            )),
        }
    }

    // ── Type parsing ──

    fn parse_type(&mut self) -> Result<Type, String> {
        match self.peek_kind() {
            Some(&TokenKind::Ident(ref s)) => {
                let s = s.clone();
                let tok = self.advance().unwrap();
                match s.as_str() {
                    "f32" => Ok(Type::Primitive(PrimitiveType::F32)),
                    "f64" => Ok(Type::Primitive(PrimitiveType::F64)),
                    "u8" => Ok(Type::Primitive(PrimitiveType::U8)),
                    "u16" => Ok(Type::Primitive(PrimitiveType::U16)),
                    "u32" => Ok(Type::Primitive(PrimitiveType::U32)),
                    "u64" => Ok(Type::Primitive(PrimitiveType::U64)),
                    "i8" => Ok(Type::Primitive(PrimitiveType::I8)),
                    "i16" => Ok(Type::Primitive(PrimitiveType::I16)),
                    "i32" => Ok(Type::Primitive(PrimitiveType::I32)),
                    "i64" => Ok(Type::Primitive(PrimitiveType::I64)),
                    "bool" => Ok(Type::Primitive(PrimitiveType::Bool)),
                    "tensor" => self.parse_tensor_type(),
                    "Pin" => self.parse_pin_type(),
                    _ => Ok(Type::Named(Ident {
                        name: s,
                        span: tok.span.clone(),
                    })),
                }
            }
            Some(&TokenKind::Ampersand) => {
                let start = self.pos;
                self.advance();
                let mutable = if self.peek_kind() == Some(&TokenKind::Mut) {
                    self.advance();
                    true
                } else {
                    false
                };
                let inner = self.parse_type()?;
                if mutable {
                    Ok(Type::MutRef {
                        inner: Box::new(inner),
                        span: span_between!(self, start),
                    })
                } else {
                    Ok(Type::Ref {
                        inner: Box::new(inner),
                        span: span_between!(self, start),
                    })
                }
            }
            Some(&TokenKind::LParen) => {
                let start = self.pos;
                self.advance();
                let mut types = vec![self.parse_type()?];
                while self.peek_kind() == Some(&TokenKind::Comma) {
                    self.advance();
                    types.push(self.parse_type()?);
                }
                self.expect(TokenKind::RParen)?;
                if self.peek_kind() == Some(&TokenKind::Arrow) {
                    self.advance();
                    let ret = self.parse_type()?;
                    Ok(Type::Function {
                        params: types,
                        ret: Box::new(ret),
                        span: span_between!(self, start),
                    })
                } else {
                    Ok(Type::Tuple {
                        types,
                        span: span_between!(self, start),
                    })
                }
            }
            _ => {
                let tok = self.peek().unwrap();
                Err(format!(
                    "expected type, got {} at line {}:{}",
                    tok.kind, tok.span.line, tok.span.col
                ))
            }
        }
    }

    fn parse_tensor_type(&mut self) -> Result<Type, String> {
        let start = self.pos;
        self.expect(TokenKind::Less)?;
        let elem = self.parse_type()?;
        self.expect(TokenKind::Comma)?;
        self.expect(TokenKind::LBracket)?;
        let mut dims = Vec::new();
        loop {
            match self.peek_kind() {
                Some(&TokenKind::IntLit(n)) => {
                    dims.push(n);
                    self.advance();
                }
                _ => break,
            }
            if self.peek_kind() == Some(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RBracket)?;
        self.expect(TokenKind::Greater)?;
        Ok(Type::Tensor {
            elem: Box::new(elem),
            dims,
            span: span_between!(self, start),
        })
    }

    fn parse_pin_type(&mut self) -> Result<Type, String> {
        let start = self.pos;
        self.expect(TokenKind::Less)?;
        let port = self.parse_type()?;
        self.expect(TokenKind::Comma)?;
        let num = match self.peek_kind() {
            Some(&TokenKind::IntLit(n)) => {
                self.advance();
                n
            }
            _ => {
                self.expect_ident()?;
                0
            }
        };
        self.expect(TokenKind::Comma)?;
        let mode = self.parse_type()?;
        self.expect(TokenKind::Greater)?;
        Ok(Type::Pin {
            port: Box::new(port),
            num,
            mode: Box::new(mode),
            span: span_between!(self, start),
        })
    }
}
