use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(start: usize, end: usize, line: usize, col: usize) -> Self {
        Span {
            start,
            end,
            line,
            col,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Pull,
    Structure,
    Let,
    Changeable,
    Loop,
    Wait,
    Async,
    Task,
    Run,
    Reward,
    Punish,
    Plastic,
    Inside,
    If,
    Elif,
    Else,
    True,
    False,
    Static,
    Break,
    Continue,
    Return,
    MutateLifecycle,

    // Borrow / move related
    Mut,
    Move,
    // Memory regions
    Arena,
    Heap,
    // Pattern matching
    Match,

    // Identifiers & literals
    Ident(String),
    IntLit(i64),
    FloatLit(f64),
    StringLit(String),

    // Operators & punctuation
    Dot,
    Comma,
    Colon,
    ColonColon,
    Equals,
    Arrow,
    FatArrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Ampersand,
    Pipe,
    Caret,
    Tilde,
    Bang,
    Greater,
    Less,
    GreaterEq,
    LessEq,
    EqEq,
    BangEq,
    AndAnd,
    OrOr,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Hash,

    // Special
    Newline,
    Indent,
    Dedent,
    Eof,

    // Error
    Error(String),
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::Pull => write!(f, "pull"),
            TokenKind::Structure => write!(f, "structure"),
            TokenKind::Let => write!(f, "let"),
            TokenKind::Changeable => write!(f, "changeable"),
            TokenKind::Loop => write!(f, "loop"),
            TokenKind::Wait => write!(f, "wait"),
            TokenKind::Async => write!(f, "async"),
            TokenKind::Task => write!(f, "task"),
            TokenKind::Run => write!(f, "run"),
            TokenKind::Reward => write!(f, "reward"),
            TokenKind::Punish => write!(f, "punish"),
            TokenKind::Plastic => write!(f, "plastic"),
            TokenKind::Inside => write!(f, "inside"),
            TokenKind::If => write!(f, "if"),
            TokenKind::Elif => write!(f, "elif"),
            TokenKind::Else => write!(f, "else"),
            TokenKind::True => write!(f, "true"),
            TokenKind::False => write!(f, "false"),
            TokenKind::Static => write!(f, "static"),
            TokenKind::Break => write!(f, "break"),
            TokenKind::Continue => write!(f, "continue"),
            TokenKind::Return => write!(f, "return"),
            TokenKind::MutateLifecycle => write!(f, "mutate_lifecycle"),
            TokenKind::Mut => write!(f, "mut"),
            TokenKind::Move => write!(f, "move"),
            TokenKind::Arena => write!(f, "arena"),
            TokenKind::Heap => write!(f, "heap"),
            TokenKind::Match => write!(f, "match"),
            TokenKind::Ident(s) => write!(f, "ident({})", s),
            TokenKind::IntLit(n) => write!(f, "int({})", n),
            TokenKind::FloatLit(n) => write!(f, "float({})", n),
            TokenKind::StringLit(s) => write!(f, "string({})", s),
            TokenKind::Dot => write!(f, "."),
            TokenKind::Comma => write!(f, ","),
            TokenKind::Colon => write!(f, ":"),
            TokenKind::ColonColon => write!(f, "::"),
            TokenKind::Equals => write!(f, "="),
            TokenKind::Arrow => write!(f, "->"),
            TokenKind::FatArrow => write!(f, "=>"),
            TokenKind::Plus => write!(f, "+"),
            TokenKind::Minus => write!(f, "-"),
            TokenKind::Star => write!(f, "*"),
            TokenKind::Slash => write!(f, "/"),
            TokenKind::Percent => write!(f, "%"),
            TokenKind::Ampersand => write!(f, "&"),
            TokenKind::Pipe => write!(f, "|"),
            TokenKind::Caret => write!(f, "^"),
            TokenKind::Tilde => write!(f, "~"),
            TokenKind::Bang => write!(f, "!"),
            TokenKind::Greater => write!(f, ">"),
            TokenKind::Less => write!(f, "<"),
            TokenKind::GreaterEq => write!(f, ">="),
            TokenKind::LessEq => write!(f, "<="),
            TokenKind::EqEq => write!(f, "=="),
            TokenKind::BangEq => write!(f, "!="),
            TokenKind::AndAnd => write!(f, "&&"),
            TokenKind::OrOr => write!(f, "||"),
            TokenKind::LParen => write!(f, "("),
            TokenKind::RParen => write!(f, ")"),
            TokenKind::LBrace => write!(f, "{{"),
            TokenKind::RBrace => write!(f, "}}"),
            TokenKind::LBracket => write!(f, "["),
            TokenKind::RBracket => write!(f, "]"),
            TokenKind::Hash => write!(f, "#"),
            TokenKind::Newline => write!(f, "\\n"),
            TokenKind::Indent => write!(f, "INDENT"),
            TokenKind::Dedent => write!(f, "DEDENT"),
            TokenKind::Eof => write!(f, "EOF"),
            TokenKind::Error(e) => write!(f, "error({})", e),
        }
    }
}

pub struct Tokenizer<'a> {
    source: &'a str,
    pos: usize,
    line: usize,
    col: usize,
    indent_stack: Vec<usize>,
    pending: Vec<Token>,
    bol: bool,
}

impl<'a> Tokenizer<'a> {
    pub fn new(source: &'a str) -> Self {
        Tokenizer {
            source,
            pos: 0,
            line: 1,
            col: 1,
            indent_stack: vec![0],
            pending: Vec::new(),
            bol: true,
        }
    }

    fn peek_byte(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let b = self.source.as_bytes().get(self.pos).copied()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn skip_comment(&mut self) {
        while let Some(b) = self.peek_byte() {
            if b == b'\n' {
                return;
            }
            self.advance();
        }
    }

    fn error_token(&self, start: usize, msg: &str, start_col: usize) -> Token {
        Token {
            kind: TokenKind::Error(msg.to_string()),
            span: Span::new(start, self.pos, self.line, start_col),
        }
    }

    /// Compute indentation level of the current line.
    /// Returns None for blank/comment lines (don't affect stack).
    fn compute_indent(&mut self) -> Option<usize> {
        let mut indent = 0;
        loop {
            match self.peek_byte() {
                Some(b' ') => {
                    indent += 1;
                    self.advance();
                }
                Some(b'\t') => {
                    indent += 4;
                    self.advance();
                }
                Some(b'\r') => {
                    self.advance();
                }
                Some(b'\n') | None => return None, // blank line
                Some(b'#') => {
                    self.skip_comment();
                    return None;
                } // comment line
                _ => return Some(indent),
            }
        }
    }

    /// Read the next raw token (no indentation processing)
    fn read_token(&mut self) -> Option<Token> {
        loop {
            match self.peek_byte() {
                Some(b' ') | Some(b'\t') | Some(b'\r') => {
                    self.advance();
                }
                Some(b'#') => {
                    self.skip_comment();
                }
                _ => break,
            }
        }

        if self.pos >= self.source.len() {
            return None;
        }

        let start = self.pos;
        let start_col = self.col;
        let ch = self.advance()?;

        macro_rules! tok {
            ($kind:expr) => {
                Some(Token {
                    kind: $kind,
                    span: Span::new(start, self.pos, self.line, start_col),
                })
            };
        }

        match ch {
            b'\n' => tok!(TokenKind::Newline),
            b'.' => tok!(TokenKind::Dot),
            b',' => tok!(TokenKind::Comma),
            b':' => {
                if self.peek_is(b':') {
                    self.advance();
                    tok!(TokenKind::ColonColon)
                } else {
                    tok!(TokenKind::Colon)
                }
            }
            b'=' => {
                if self.peek_is(b'=') {
                    self.advance();
                    tok!(TokenKind::EqEq)
                } else if self.peek_is(b'>') {
                    self.advance();
                    tok!(TokenKind::FatArrow)
                } else {
                    tok!(TokenKind::Equals)
                }
            }
            b'+' => tok!(TokenKind::Plus),
            b'-' => {
                if self.peek_is(b'>') {
                    self.advance();
                    tok!(TokenKind::Arrow)
                } else {
                    tok!(TokenKind::Minus)
                }
            }
            b'*' => tok!(TokenKind::Star),
            b'/' => {
                if self.peek_is(b'/') {
                    self.skip_comment();
                    self.read_token()
                } else {
                    tok!(TokenKind::Slash)
                }
            }
            b'%' => tok!(TokenKind::Percent),
            b'&' => {
                if self.peek_is(b'&') {
                    self.advance();
                    tok!(TokenKind::AndAnd)
                } else {
                    tok!(TokenKind::Ampersand)
                }
            }
            b'|' => {
                if self.peek_is(b'|') {
                    self.advance();
                    tok!(TokenKind::OrOr)
                } else {
                    tok!(TokenKind::Pipe)
                }
            }
            b'^' => tok!(TokenKind::Caret),
            b'~' => tok!(TokenKind::Tilde),
            b'!' => {
                if self.peek_is(b'=') {
                    self.advance();
                    tok!(TokenKind::BangEq)
                } else {
                    tok!(TokenKind::Bang)
                }
            }
            b'>' => {
                if self.peek_is(b'=') {
                    self.advance();
                    tok!(TokenKind::GreaterEq)
                } else {
                    tok!(TokenKind::Greater)
                }
            }
            b'<' => {
                if self.peek_is(b'=') {
                    self.advance();
                    tok!(TokenKind::LessEq)
                } else {
                    tok!(TokenKind::Less)
                }
            }
            b'(' => tok!(TokenKind::LParen),
            b')' => tok!(TokenKind::RParen),
            b'{' => tok!(TokenKind::LBrace),
            b'}' => tok!(TokenKind::RBrace),
            b'[' => tok!(TokenKind::LBracket),
            b']' => tok!(TokenKind::RBracket),
            b'#' => {
                self.skip_comment();
                self.read_token()
            }
            b'"' | b'\'' => self.read_string(start, start_col, ch),
            b if b.is_ascii_digit() => self.read_number(start, start_col, b),
            b if b.is_ascii_alphabetic() || b == b'_' => {
                self.read_ident_or_keyword(start, start_col, b)
            }
            _ => Some(self.error_token(
                start,
                &format!("unexpected character '{}'", ch as char),
                start_col,
            )),
        }
    }

    fn peek_is(&self, ch: u8) -> bool {
        self.peek_byte() == Some(ch)
    }

    fn read_string(&mut self, start: usize, start_col: usize, quote: u8) -> Option<Token> {
        let mut s = Vec::new();
        loop {
            match self.advance() {
                None | Some(b'\n') => {
                    return Some(self.error_token(start, "unterminated string literal", start_col))
                }
                Some(b'\\') => match self.advance() {
                    Some(b'n') => s.push(b'\n'),
                    Some(b't') => s.push(b'\t'),
                    Some(b'r') => s.push(b'\r'),
                    Some(b'0') => s.push(b'\0'),
                    Some(b'\\') => s.push(b'\\'),
                    Some(b'"') => s.push(b'"'),
                    Some(b'\'') => s.push(b'\''),
                    Some(c) => s.push(c),
                    None => return Some(self.error_token(start, "unterminated string", start_col)),
                },
                Some(c) if c == quote => break,
                Some(c) => s.push(c),
            }
        }
        Some(Token {
            kind: TokenKind::StringLit(
                String::from_utf8(s).expect("UTF-8 source with ASCII escapes"),
            ),
            span: Span::new(start, self.pos, self.line, start_col),
        })
    }

    fn read_number(&mut self, start: usize, start_col: usize, first: u8) -> Option<Token> {
        let mut is_float = false;
        let mut num_str = String::new();
        num_str.push(first as char);
        loop {
            match self.peek_byte() {
                Some(b) if b.is_ascii_digit() => num_str.push(self.advance().unwrap() as char),
                Some(b'.') => {
                    if self.pos + 1 < self.source.len()
                        && self.source.as_bytes()[self.pos + 1].is_ascii_digit()
                    {
                        is_float = true;
                        num_str.push(self.advance().unwrap() as char);
                    } else {
                        break;
                    }
                }
                Some(b'e') | Some(b'E') => {
                    is_float = true;
                    num_str.push(self.advance().unwrap() as char);
                    if self.peek_is(b'+') || self.peek_is(b'-') {
                        num_str.push(self.advance().unwrap() as char);
                    }
                }
                Some(b'_') => {
                    self.advance();
                }
                _ => break,
            }
        }
        if is_float {
            num_str
                .parse::<f64>()
                .ok()
                .map(|n| Token {
                    kind: TokenKind::FloatLit(n),
                    span: Span::new(start, self.pos, self.line, start_col),
                })
                .or_else(|| Some(self.error_token(start, "invalid float literal", start_col)))
        } else {
            num_str
                .parse::<i64>()
                .ok()
                .map(|n| Token {
                    kind: TokenKind::IntLit(n),
                    span: Span::new(start, self.pos, self.line, start_col),
                })
                .or_else(|| Some(self.error_token(start, "invalid integer literal", start_col)))
        }
    }

    fn read_ident_or_keyword(
        &mut self,
        start: usize,
        start_col: usize,
        first: u8,
    ) -> Option<Token> {
        let mut ident = String::new();
        ident.push(first as char);
        while let Some(next) = self.peek_byte() {
            if next.is_ascii_alphanumeric() || next == b'_' {
                ident.push(self.advance().unwrap() as char);
            } else {
                break;
            }
        }
        let kind = match ident.as_str() {
            "pull" => TokenKind::Pull,
            "structure" => TokenKind::Structure,
            "let" => TokenKind::Let,
            "changeable" => TokenKind::Changeable,
            "loop" => TokenKind::Loop,
            "wait" => TokenKind::Wait,
            "async" => TokenKind::Async,
            "task" => TokenKind::Task,
            "run" => TokenKind::Run,
            "reward" => TokenKind::Reward,
            "punish" => TokenKind::Punish,
            "plastic" => TokenKind::Plastic,
            "inside" => TokenKind::Inside,
            "if" => TokenKind::If,
            "elif" => TokenKind::Elif,
            "else" => TokenKind::Else,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "static" => TokenKind::Static,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "return" => TokenKind::Return,
            "mutate_lifecycle" => TokenKind::MutateLifecycle,
            "mut" => TokenKind::Mut,
            "move" => TokenKind::Move,
            "arena" => TokenKind::Arena,
            "heap" => TokenKind::Heap,
            "match" => TokenKind::Match,
            _ => TokenKind::Ident(ident),
        };
        Some(Token {
            kind,
            span: Span::new(start, self.pos, self.line, start_col),
        })
    }
}

impl<'a> Iterator for Tokenizer<'a> {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        // Drain pending tokens
        if !self.pending.is_empty() {
            return Some(self.pending.remove(0));
        }

        // Handle beginning of line — compute indentation
        if self.bol {
            self.bol = false;
            let indent = self.compute_indent();
            if let Some(indent) = indent {
                let current = *self.indent_stack.last().unwrap();
                if indent > current {
                    self.indent_stack.push(indent);
                    let start = self.pos;
                    return Some(Token {
                        kind: TokenKind::Indent,
                        span: Span::new(start, start, self.line, 1),
                    });
                } else if indent < current {
                    let mut popped = false;
                    while *self.indent_stack.last().unwrap() > indent {
                        self.indent_stack.pop();
                        popped = true;
                        let start = self.pos;
                        self.pending.push(Token {
                            kind: TokenKind::Dedent,
                            span: Span::new(start, start, self.line, 1),
                        });
                    }
                    if *self.indent_stack.last().unwrap() != indent {
                        let start = self.pos;
                        return Some(Token {
                            kind: TokenKind::Error(
                                "indentation does not match any outer level".to_string(),
                            ),
                            span: Span::new(start, start, self.line, 1),
                        });
                    }
                    if popped && !self.pending.is_empty() {
                        return Some(self.pending.remove(0));
                    }
                }
            }
        }

        let tok = self.read_token();
        if let Some(ref t) = tok {
            if t.kind == TokenKind::Newline {
                self.bol = true;
            }
        }
        tok
    }
}

/// Tokenize source text and insert INDENT/DEDENT tokens.
/// Returns a flat Vec<Token> with EOF appended.
pub fn tokenize(source: &str) -> Vec<Token> {
    let tokenizer = Tokenizer::new(source);
    let mut tokens: Vec<Token> = tokenizer.collect();
    // Blank and comment-only lines add no meaning: keep one newline per run.
    tokens.dedup_by(|b, a| b.kind == TokenKind::Newline && a.kind == TokenKind::Newline);

    // Calculate final indentation depth for DEDENTs
    let indent_count = tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Indent)
        .count();
    let dedent_count = tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Dedent)
        .count();
    let open_inds = indent_count.saturating_sub(dedent_count);

    for _ in 0..open_inds {
        if let Some(last) = tokens.last() {
            tokens.push(Token {
                kind: TokenKind::Dedent,
                span: Span::new(last.span.end, last.span.end, last.span.line, last.span.col),
            });
        }
    }

    // Append EOF
    if let Some(last) = tokens.last() {
        tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(last.span.end, last.span.end, last.span.line, last.span.col),
        });
    } else {
        tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(0, 0, 1, 1),
        });
    }

    tokens
}
