//! Turns source text into tokens. Indentation becomes Indent / Dedent tokens.

use crate::ast::Pos;
use crate::diag::Diag;

#[derive(Debug, Clone, PartialEq)]
pub enum RawPart {
    Lit(String),
    Code(String, Pos),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Dec(f64),
    Text(Vec<RawPart>),
    Newline,
    Indent,
    Dedent,
    Eof,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    ColonColon,
    Dot,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    Lt,
    Gt,
    Le,
    Ge,
}

pub fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(n) => format!("the number {n}"),
        Tok::Dec(n) => format!("the number {n}"),
        Tok::Text(_) => "some text".into(),
        Tok::Newline => "the end of the line".into(),
        Tok::Indent => "an indented line".into(),
        Tok::Dedent => "the end of the block".into(),
        Tok::Eof => "the end of the file".into(),
        Tok::LParen => "`(`".into(),
        Tok::RParen => "`)`".into(),
        Tok::LBracket => "`[`".into(),
        Tok::RBracket => "`]`".into(),
        Tok::LBrace => "`{`".into(),
        Tok::RBrace => "`}`".into(),
        Tok::Comma => "`,`".into(),
        Tok::Colon => "`:`".into(),
        Tok::ColonColon => "`::`".into(),
        Tok::Dot => "`.`".into(),
        Tok::Arrow => "`->`".into(),
        Tok::Plus => "`+`".into(),
        Tok::Minus => "`-`".into(),
        Tok::Star => "`*`".into(),
        Tok::Slash => "`/`".into(),
        Tok::Percent => "`%`".into(),
        Tok::Assign => "`=`".into(),
        Tok::Lt => "`<`".into(),
        Tok::Gt => "`>`".into(),
        Tok::Le => "`<=`".into(),
        Tok::Ge => "`>=`".into(),
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

pub fn lex(src: &str) -> Result<Vec<Token>, Diag> {
    lex_file(src, 0)
}

pub fn lex_file(src: &str, file: u16) -> Result<Vec<Token>, Diag> {
    Lexer::new(src, Pos { line: 1, col: 1, file }, false).run()
}

/// Lex the code inside `{...}` in a piece of text.
pub fn lex_expr(src: &str, base: Pos) -> Result<Vec<Token>, Diag> {
    Lexer::new(src, base, true).run()
}

struct Lexer {
    chars: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
    toks: Vec<Token>,
    indents: Vec<usize>,
    depth: i32,
    expr_mode: bool,
    at_line_start: bool,
    file: u16,
}

impl Lexer {
    fn new(src: &str, base: Pos, expr_mode: bool) -> Self {
        Lexer {
            chars: src.chars().collect(),
            i: 0,
            line: base.line,
            col: base.col,
            toks: Vec::new(),
            indents: vec![0],
            depth: 0,
            expr_mode,
            at_line_start: !expr_mode,
            file: base.file,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }
    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.i + n).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.i).copied()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }
    fn pos(&self) -> Pos {
        Pos { line: self.line, col: self.col, file: self.file }
    }
    fn push(&mut self, tok: Tok, pos: Pos) {
        self.toks.push(Token { tok, pos });
    }
    fn skip_comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.bump();
        }
    }

    fn run(mut self) -> Result<Vec<Token>, Diag> {
        loop {
            if self.at_line_start && self.depth == 0 {
                let mut width = 0usize;
                while let Some(c) = self.peek() {
                    match c {
                        ' ' => width += 1,
                        '\t' => width += 4,
                        _ => break,
                    }
                    self.bump();
                }
                match self.peek() {
                    None => break,
                    Some('\n') | Some('\r') => {
                        self.bump();
                        continue;
                    }
                    Some('-') if self.peek_at(1) == Some('-') => {
                        self.skip_comment();
                        continue;
                    }
                    _ => {}
                }
                self.at_line_start = false;
                let pos = self.pos();
                let cur = *self.indents.last().unwrap();
                if width > cur {
                    self.indents.push(width);
                    self.push(Tok::Indent, pos);
                } else if width < cur {
                    while width < *self.indents.last().unwrap() {
                        self.indents.pop();
                        self.push(Tok::Dedent, pos);
                    }
                    if width != *self.indents.last().unwrap() {
                        return Err(Diag::new(pos, "This line's indentation doesn't line up with any block above it")
                            .hint(
                                "Use exactly the same number of spaces as the lines of the block you want to continue",
                            ));
                    }
                }
            }
            let c = match self.peek() {
                None => break,
                Some(c) => c,
            };
            let pos = self.pos();
            match c {
                '\n' => {
                    self.bump();
                    if self.depth == 0 && !self.expr_mode {
                        if let Some(last) = self.toks.last()
                            && last.tok != Tok::Newline
                        {
                            self.push(Tok::Newline, pos);
                        }
                        self.at_line_start = true;
                    }
                }
                ' ' | '\t' | '\r' => {
                    self.bump();
                }
                '-' if self.peek_at(1) == Some('-') => self.skip_comment(),
                '"' => self.string()?,
                c if c.is_ascii_digit() => self.number()?,
                c if c.is_alphabetic() || c == '_' => {
                    let mut s = String::new();
                    while let Some(c) = self.peek() {
                        if c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace()) {
                            s.push(c);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    self.push(Tok::Ident(s), pos);
                }
                _ => self.punct(c, pos)?,
            }
        }
        if !self.expr_mode {
            let pos = self.pos();
            if let Some(last) = self.toks.last()
                && last.tok != Tok::Newline
            {
                self.push(Tok::Newline, pos);
            }
            while self.indents.len() > 1 {
                self.indents.pop();
                self.push(Tok::Dedent, pos);
            }
        }
        let pos = self.pos();
        self.push(Tok::Eof, pos);
        Ok(self.toks)
    }

    fn punct(&mut self, c: char, pos: Pos) -> Result<(), Diag> {
        let next = self.peek_at(1);
        let two = |t: Tok| (t, 2usize);
        let (tok, len) = match (c, next) {
            ('=', Some('=')) => {
                return Err(Diag::new(pos, "NHSP uses the word `is` to compare, not `==`")
                    .hint("Write `if age is 18` (and `is not` for not equal)"));
            }
            ('!', Some('=')) => {
                return Err(Diag::new(pos, "NHSP uses `is not` to check that two values differ, not `!=`")
                    .hint("Write `if name is not \"Ram\"`"));
            }
            ('+', Some('=')) | ('-', Some('=')) | ('*', Some('=')) | ('/', Some('=')) => {
                return Err(Diag::new(pos, format!("NHSP has one way to change a variable, so `{c}=` isn't used"))
                    .hint(format!("Write `set count = count {c} 1`")));
            }
            (':', Some(':')) => two(Tok::ColonColon),
            ('-', Some('>')) => two(Tok::Arrow),
            ('<', Some('=')) => two(Tok::Le),
            ('>', Some('=')) => two(Tok::Ge),
            ('(', _) => (Tok::LParen, 1),
            (')', _) => (Tok::RParen, 1),
            ('[', _) => (Tok::LBracket, 1),
            (']', _) => (Tok::RBracket, 1),
            ('{', _) => (Tok::LBrace, 1),
            ('}', _) => (Tok::RBrace, 1),
            (',', _) => (Tok::Comma, 1),
            (':', _) => (Tok::Colon, 1),
            ('.', _) => (Tok::Dot, 1),
            ('+', _) => (Tok::Plus, 1),
            ('-', _) => (Tok::Minus, 1),
            ('*', _) => (Tok::Star, 1),
            ('/', _) => (Tok::Slash, 1),
            ('%', _) => (Tok::Percent, 1),
            ('=', _) => (Tok::Assign, 1),
            ('<', _) => (Tok::Lt, 1),
            ('>', _) => (Tok::Gt, 1),
            ('!', _) => {
                return Err(Diag::new(pos, "NHSP uses the word `not` instead of `!`").hint("Write `if not done`"));
            }
            ('&', _) => {
                return Err(Diag::new(pos, "NHSP uses the word `and` instead of `&&`").hint("Write `if a and b`"));
            }
            ('|', _) => return Err(Diag::new(pos, "NHSP uses the word `or` instead of `||`").hint("Write `if a or b`")),
            (';', _) => {
                return Err(
                    Diag::new(pos, "NHSP doesn't use `;`").hint("Remove it and put each statement on its own line")
                );
            }
            ('\'', _) => {
                return Err(Diag::new(pos, "Text goes inside double quotes").hint("Write \"hello\" instead of 'hello'"));
            }
            ('#', _) => return Err(Diag::new(pos, "Comments start with `--` in NHSP").hint("Write `-- my note`")),
            _ => return Err(Diag::new(pos, format!("I don't understand the character `{c}` here"))),
        };
        match tok {
            Tok::LParen | Tok::LBracket | Tok::LBrace => self.depth += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace => self.depth -= 1,
            _ => {}
        }
        for _ in 0..len {
            self.bump();
        }
        self.push(tok, pos);
        Ok(())
    }

    fn number(&mut self) -> Result<(), Diag> {
        let pos = self.pos();
        let mut s = String::new();
        let mut is_dec = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                s.push(c);
                self.bump();
            } else if c == '_' {
                self.bump();
            } else if c == '.' && !is_dec && self.peek_at(1).is_some_and(|d| d.is_ascii_digit()) {
                is_dec = true;
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if is_dec {
            let v: f64 = s.parse().map_err(|_| Diag::new(pos, "This decimal number isn't valid"))?;
            self.push(Tok::Dec(v), pos);
        } else {
            let v: i64 = s.parse().map_err(|_| {
                Diag::new(pos, "This number is too big")
                    .hint("Whole numbers go up to 9223372036854775807; use a Decimal like 1.0e20 for bigger values")
            })?;
            self.push(Tok::Int(v), pos);
        }
        Ok(())
    }

    fn string(&mut self) -> Result<(), Diag> {
        let start = self.pos();
        self.bump(); // opening quote
        let mut parts = Vec::new();
        let mut lit = String::new();
        loop {
            let c = match self.peek() {
                None | Some('\n') => {
                    return Err(Diag::new(start, "This text is missing its closing `\"`")
                        .hint("Text must end with `\"` on the same line"));
                }
                Some(c) => c,
            };
            match c {
                '"' => {
                    self.bump();
                    break;
                }
                '\\' => {
                    let epos = self.pos();
                    self.bump();
                    let e = self.bump();
                    match e {
                        Some('n') => lit.push('\n'),
                        Some('t') => lit.push('\t'),
                        Some('\\') => lit.push('\\'),
                        Some('"') => lit.push('"'),
                        Some('{') => lit.push('{'),
                        Some('}') => lit.push('}'),
                        _ => {
                            return Err(Diag::new(epos, "Unknown escape in text")
                                .hint("Use \\n (new line), \\t (tab), \\\\, \\\", \\{ or \\}"));
                        }
                    }
                }
                '{' => {
                    let open = self.pos();
                    self.bump();
                    let code_pos = self.pos();
                    let mut code = String::new();
                    let mut nest = 0;
                    let mut in_str = false;
                    loop {
                        match self.peek() {
                            None | Some('\n') => {
                                return Err(Diag::new(open, "This `{` inside text is never closed")
                                    .hint("Close it with `}`, or write \\{ to show a real brace"));
                            }
                            Some('"') => {
                                in_str = !in_str;
                                code.push('"');
                                self.bump();
                            }
                            Some('{') if !in_str => {
                                nest += 1;
                                code.push('{');
                                self.bump();
                            }
                            Some('}') if !in_str => {
                                self.bump();
                                if nest == 0 {
                                    break;
                                }
                                nest -= 1;
                                code.push('}');
                            }
                            Some(c) => {
                                code.push(c);
                                self.bump();
                            }
                        }
                    }
                    if code.trim().is_empty() {
                        return Err(Diag::new(open, "Empty `{}` inside text")
                            .hint("Put a name inside, like {name}, or write \\{ \\}"));
                    }
                    if !lit.is_empty() {
                        parts.push(RawPart::Lit(std::mem::take(&mut lit)));
                    }
                    parts.push(RawPart::Code(code, code_pos));
                }
                _ => {
                    lit.push(c);
                    self.bump();
                }
            }
        }
        if !lit.is_empty() || parts.is_empty() {
            parts.push(RawPart::Lit(lit));
        }
        self.push(Tok::Text(parts), start);
        Ok(())
    }
}
