//! Recursive-descent parser. One rule per sentence shape; see docs/SPEC.md.

use crate::ast::*;
use crate::diag::Diag;
use crate::lexer::{self, RawPart, Tok, Token, describe};

/// Words that always mean the same thing and can't be used as names.
pub const RESERVED: &[&str] = &[
    "let",
    "var",
    "set",
    "to",
    "if",
    "else",
    "while",
    "repeat",
    "times",
    "forever",
    "for",
    "each",
    "in",
    "give",
    "fail",
    "stop",
    "skip",
    "show",
    "check",
    "when",
    "otherwise",
    "attempt",
    "expect",
    "window",
    "thing",
    "choice",
    "test",
    "use",
    "allow",
    "and",
    "or",
    "not",
    "is",
    "yes",
    "no",
    "nothing",
    "me",
    "until",
    "can",
    "by",
    "true",
    "false",
    "null",
    "return",
    "fn",
    "def",
    "function",
    "class",
    "else_if",
    "elif",
];

const UI_WORDS: &[&str] = &[
    "title", "text", "note", "button", "input", "slider", "checkbox", "progress", "row", "column", "card", "divider",
    "space",
];

pub fn parse(src: &str) -> Result<Program, Diag> {
    parse_file(src, 0)
}

/// Parse one source file; `file` tags every position so errors point to the right file.
pub fn parse_file(src: &str, file: u16) -> Result<Program, Diag> {
    let toks = lexer::lex_file(src, file)?;
    let mut ids = 0u32;
    let mut p = Parser { toks, i: 0, ids: &mut ids, window_depth: 0, lambda_ok: false };
    p.parse_program()
}

pub struct Parser<'a> {
    toks: Vec<Token>,
    i: usize,
    ids: &'a mut u32,
    window_depth: u32,
    lambda_ok: bool,
}

fn reserved_hint(w: &str) -> Option<&'static str> {
    match w {
        "true" => Some("NHSP writes yes and no for true and false"),
        "false" => Some("NHSP writes yes and no for true and false"),
        "null" => Some("NHSP writes `nothing` for a missing value"),
        "return" => Some("NHSP uses `give` to hand back a value, like `give total`"),
        "fn" | "def" | "function" => Some("Functions start with `to`, like `to greet(name: Text)`"),
        "class" => Some("Use `thing` to describe a kind of object"),
        "elif" | "else_if" => Some("Write `else if`"),
        _ => None,
    }
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        let j = (self.i + n).min(self.toks.len() - 1);
        &self.toks[j].tok
    }
    fn pos(&self) -> Pos {
        self.toks[self.i].pos
    }
    fn bump(&mut self) -> Token {
        let t = self.toks[self.i].clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == w)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(w) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn expect_word(&mut self, w: &str, hint: &str) -> Result<(), Diag> {
        if self.eat_word(w) {
            Ok(())
        } else {
            Err(Diag::new(self.pos(), format!("I expected the word `{w}` here, but found {}", describe(self.peek())))
                .hint(hint))
        }
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == t {
            self.bump();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: Tok, hint: &str) -> Result<Pos, Diag> {
        if self.peek() == &t {
            Ok(self.bump().pos)
        } else {
            Err(Diag::new(self.pos(), format!("I expected {} here, but found {}", describe(&t), describe(self.peek())))
                .hint(hint))
        }
    }
    /// A name chosen by the programmer (not a special word).
    fn name(&mut self, what: &str) -> Result<(String, Pos), Diag> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Ident(s) => {
                if RESERVED.contains(&s.as_str()) {
                    let d = Diag::new(pos, format!("`{s}` is a special word in NHSP, so it can't be used as {what}"));
                    return Err(match reserved_hint(&s) {
                        Some(h) => d.hint(h),
                        None => d.hint("Pick another name, for example add a word: `my_".to_string() + &s + "`"),
                    });
                }
                self.bump();
                Ok((s, pos))
            }
            t => Err(Diag::new(pos, format!("I expected {what} here, but found {}", describe(&t)))),
        }
    }
    /// Any word, including special ones (used after `.` and in `allow`).
    fn any_word(&mut self, what: &str) -> Result<(String, Pos), Diag> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Ident(s) => {
                self.bump();
                Ok((s, pos))
            }
            t => Err(Diag::new(pos, format!("I expected {what} here, but found {}", describe(&t)))),
        }
    }
    fn string_lit(&mut self, what: &str) -> Result<String, Diag> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Text(parts) => {
                let mut s = String::new();
                for p in parts {
                    match p {
                        RawPart::Lit(l) => s.push_str(&l),
                        RawPart::Code(..) => {
                            return Err(Diag::new(pos, format!("{what} must be plain text without {{...}}")));
                        }
                    }
                }
                self.bump();
                Ok(s)
            }
            t => Err(Diag::new(pos, format!("I expected {what} in double quotes here, but found {}", describe(&t)))),
        }
    }
    fn new_id(&mut self) -> u32 {
        *self.ids += 1;
        *self.ids
    }
    fn mk(&mut self, kind: ExprKind, pos: Pos) -> Expr {
        Expr { id: self.new_id(), kind, pos }
    }
    fn end_stmt(&mut self) -> Result<(), Diag> {
        match self.peek() {
            Tok::Newline => {
                self.bump();
                Ok(())
            }
            Tok::Eof | Tok::Dedent => Ok(()),
            Tok::Assign => Err(Diag::new(self.pos(), "To change a value, start the line with `set`")
                .hint("Write `set name = value` (and create it first with `var name = value`)")),
            t => Err(Diag::new(self.pos(), format!("I expected this line to end here, but found {}", describe(t)))
                .hint("Each statement goes on its own line")),
        }
    }

    // ------------------------------------------------------------------ program

    pub fn parse_program(&mut self) -> Result<Program, Diag> {
        let mut p = Program::default();
        loop {
            while self.eat(&Tok::Newline) {}
            if *self.peek() == Tok::Eof {
                break;
            }
            if self.is_word("to") {
                p.items.push(Item::Func(self.parse_func()?));
            } else if self.is_word("thing") {
                p.items.push(Item::Thing(self.parse_thing()?));
            } else if self.is_word("choice") {
                p.items.push(Item::Choice(self.parse_choice()?));
            } else if self.is_word("test") {
                let pos = self.bump().pos;
                let name = self.string_lit("The test's name")?;
                let body = self.parse_block("`test`")?;
                p.items.push(Item::Test(Test { name, body, pos }));
            } else if self.is_word("use") {
                p.uses.push(self.parse_use()?);
            } else if self.is_word("allow") {
                self.bump();
                loop {
                    let w = self.any_word("a permission, like `files`")?;
                    p.allows.push(w);
                    if !self.eat(&Tok::Comma) && !self.eat_word("and") {
                        break;
                    }
                }
                self.end_stmt()?;
            } else {
                p.main.push(self.parse_stmt()?);
            }
        }
        Ok(p)
    }

    fn parse_block(&mut self, what: &str) -> Result<Vec<Stmt>, Diag> {
        if !self.eat(&Tok::Newline) {
            return Err(Diag::new(
                self.pos(),
                format!("I expected the line to end after {what}, but found {}", describe(self.peek())),
            )
            .hint("Put the block's lines on the next lines, indented by 2 or 4 spaces"));
        }
        if !self.eat(&Tok::Indent) {
            return Err(Diag::new(self.pos(), format!("{what} needs an indented block on the lines below it"))
                .hint("Indent the next lines by 2 or 4 spaces"));
        }
        let mut body = Vec::new();
        loop {
            while self.eat(&Tok::Newline) {}
            if self.eat(&Tok::Dedent) || *self.peek() == Tok::Eof {
                break;
            }
            body.push(self.parse_stmt()?);
        }
        Ok(body)
    }

    fn parse_type(&mut self) -> Result<TypeExpr, Diag> {
        let (w, pos) = self.any_word("a type, like Number or Text")?;
        Ok(match w.as_str() {
            "List" => {
                self.expect_word("of", "Write `List of Number`")?;
                TypeExpr::List(Box::new(self.parse_type()?))
            }
            "Map" => {
                self.expect_word("of", "Write `Map of Text to Number`")?;
                let k = self.parse_type()?;
                self.expect_word("to", "Write `Map of Text to Number`")?;
                let v = self.parse_type()?;
                TypeExpr::Map(Box::new(k), Box::new(v))
            }
            "Maybe" => TypeExpr::Maybe(Box::new(self.parse_type()?)),
            _ => TypeExpr::Named(w, pos),
        })
    }

    /// `to name(a: Type, b: Type) -> Type, can fail` (header only).
    fn parse_func_header(&mut self) -> Result<Func, Diag> {
        let pos = self.bump().pos; // `to`
        let (name, _) = self.name("a function name")?;
        self.expect(
            Tok::LParen,
            "A function name is followed by its inputs in brackets, like `to greet(name: Text)`, or `()` for none",
        )?;
        let mut params = Vec::new();
        while *self.peek() != Tok::RParen {
            let (pname, ppos) = self.name("an input name")?;
            self.expect(Tok::Colon, &format!("Give each input a type, like `{pname}: Number`"))?;
            let ty = self.parse_type()?;
            params.push(Param { name: pname, ty, pos: ppos });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "Close the list of inputs with `)`")?;
        let ret = if self.eat(&Tok::Arrow) { Some(self.parse_type()?) } else { None };
        let can_fail = if self.eat(&Tok::Comma) {
            self.expect_word("can", "After the comma write `can fail`")?;
            self.expect_word("fail", "Write `can fail`")?;
            true
        } else {
            false
        };
        Ok(Func { name, params, ret, can_fail, body: Vec::new(), pos })
    }

    fn parse_func(&mut self) -> Result<Func, Diag> {
        let mut f = self.parse_func_header()?;
        f.body = self.parse_block("the function header")?;
        Ok(f)
    }

    fn parse_thing(&mut self) -> Result<Thing, Diag> {
        let pos = self.bump().pos;
        let (name, _) = self.name("the thing's name")?;
        let mut t = Thing { name, fields: Vec::new(), methods: Vec::new(), pos };
        self.expect(Tok::Newline, "After `thing Name` the fields go on the next lines, indented")?;
        self.expect(Tok::Indent, "List the fields below, indented, like `name: Text`")?;
        loop {
            while self.eat(&Tok::Newline) {}
            if self.eat(&Tok::Dedent) || *self.peek() == Tok::Eof {
                break;
            }
            if self.is_word("to") {
                t.methods.push(self.parse_func()?);
            } else {
                let (f, fpos) = self.name("a field name")?;
                self.expect(Tok::Colon, &format!("Give the field a type, like `{f}: Text`"))?;
                let ty = self.parse_type()?;
                self.end_stmt()?;
                t.fields.push((f, ty, fpos));
            }
        }
        Ok(t)
    }

    fn parse_choice(&mut self) -> Result<Choice, Diag> {
        let pos = self.bump().pos;
        let (name, _) = self.name("the choice's name")?;
        let mut c = Choice { name, variants: Vec::new(), pos };
        self.expect(Tok::Newline, "After `choice Name` the options go on the next lines, indented")?;
        self.expect(Tok::Indent, "List the options below, indented, like `Circle(radius: Decimal)`")?;
        loop {
            while self.eat(&Tok::Newline) {}
            if self.eat(&Tok::Dedent) || *self.peek() == Tok::Eof {
                break;
            }
            let (vname, vpos) = self.name("an option name")?;
            let mut fields = Vec::new();
            if self.eat(&Tok::LParen) {
                let mut i = 0;
                while *self.peek() != Tok::RParen {
                    if matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::Colon {
                        let (f, _) = self.name("a field name")?;
                        self.bump();
                        fields.push((f, self.parse_type()?));
                    } else {
                        fields.push((format!("value{i}"), self.parse_type()?));
                    }
                    i += 1;
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "Close the option's fields with `)`")?;
            }
            self.end_stmt()?;
            c.variants.push(Variant { name: vname, fields, pos: vpos });
        }
        Ok(c)
    }

    fn parse_use(&mut self) -> Result<Use, Diag> {
        let pos = self.bump().pos;
        let (kind, kpos) = self.any_word("`rust`, `python`, `c` or `file`")?;
        let u = match kind.as_str() {
            "rust" => {
                self.eat_word("crate");
                let name = self.string_lit("The crate's name")?;
                let version = if self.eat_word("version") { self.string_lit("The version")? } else { "*".into() };
                self.end_stmt()?;
                Use::Rust { name, version, pos }
            }
            "python" => {
                self.eat_word("module");
                let module = self.string_lit("The module's name")?;
                let alias = if self.eat_word("as") {
                    self.name("a short name")?.0
                } else {
                    module.rsplit('.').next().unwrap_or(&module).replace('-', "_")
                };
                self.end_stmt()?;
                Use::Python { module, alias, pos }
            }
            "c" => {
                self.eat_word("library");
                let lib = self.string_lit("The library's name")?;
                self.expect(Tok::Newline, "List the C functions you want on the next lines, indented")?;
                self.expect(Tok::Indent, "List the C functions below, indented, like `to cos(x: Decimal) -> Decimal`")?;
                let mut funcs = Vec::new();
                loop {
                    while self.eat(&Tok::Newline) {}
                    if self.eat(&Tok::Dedent) || *self.peek() == Tok::Eof {
                        break;
                    }
                    if !self.is_word("to") {
                        return Err(Diag::new(self.pos(), "Each C function is described with `to`, like `to cos(x: Decimal) -> Decimal`"));
                    }
                    let f = self.parse_func_header()?;
                    self.end_stmt()?;
                    funcs.push(f);
                }
                Use::C { lib, funcs, pos }
            }
            "file" => {
                let path = self.string_lit("The file's path")?;
                self.end_stmt()?;
                Use::File { path, pos }
            }
            _ => {
                return Err(Diag::new(kpos, format!("I don't know how to use `{kind}`"))
                    .hint("Write `use rust \"crate\"`, `use python \"module\"`, `use c library \"name\"` or `use file \"helpers.nhsp\"`"))
            }
        };
        Ok(u)
    }

    // ---------------------------------------------------------------- statements

    fn parse_stmt(&mut self) -> Result<Stmt, Diag> {
        let pos = self.pos();
        if *self.peek() == Tok::Indent {
            return Err(Diag::new(pos, "This line is indented, but nothing above it starts a block").hint(
                "Line it up with the line above, or end the line above with something that takes a block (like `if`)",
            ));
        }
        let w = match self.peek() {
            Tok::Ident(s) => s.clone(),
            _ => String::new(),
        };
        let kind = match w.as_str() {
            "let" | "var" => {
                self.bump();
                let (name, _) = self.name("a name")?;
                let ty = if self.eat(&Tok::Colon) { Some(self.parse_type()?) } else { None };
                self.expect(Tok::Assign, &format!("Give `{name}` a starting value, like `{w} {name} = 0`"))?;
                let value = self.parse_expr()?;
                self.end_stmt()?;
                StmtKind::Let { name, mutable: w == "var", ty, value }
            }
            "set" => {
                self.bump();
                let target = self.parse_postfix()?;
                if !matches!(
                    target.kind,
                    ExprKind::Ident(_) | ExprKind::Index { .. } | ExprKind::Member { args: None, .. }
                ) {
                    return Err(Diag::new(target.pos, "`set` changes a variable, a field or a list item")
                        .hint("Write `set count = 5`, `set person.age = 30` or `set scores[0] = 10`"));
                }
                self.expect(Tok::Assign, "Write `set name = value`")?;
                let value = self.parse_expr()?;
                self.end_stmt()?;
                StmtKind::Set { target, value }
            }
            "if" => {
                self.bump();
                let cond = self.parse_expr()?;
                let then = self.parse_block("`if`")?;
                let mut elifs = Vec::new();
                let mut els = None;
                while self.is_word("else") {
                    self.bump();
                    if self.eat_word("if") {
                        let c = self.parse_expr()?;
                        let b = self.parse_block("`else if`")?;
                        elifs.push((c, b));
                    } else {
                        els = Some(self.parse_block("`else`")?);
                        break;
                    }
                }
                StmtKind::If { cond, then, elifs, els }
            }
            "while" => {
                self.bump();
                let cond = self.parse_expr()?;
                let body = self.parse_block("`while`")?;
                StmtKind::While { cond, body }
            }
            "repeat" => {
                self.bump();
                if self.eat_word("forever") {
                    let body = self.parse_block("`repeat forever`")?;
                    StmtKind::Repeat { count: None, body }
                } else {
                    let count = self.parse_expr()?;
                    self.expect_word("times", "Write `repeat 3 times` or `repeat forever`")?;
                    let body = self.parse_block("`repeat`")?;
                    StmtKind::Repeat { count: Some(count), body }
                }
            }
            "for" => {
                self.bump();
                self.expect_word("each", "Loops are written `for each item in list`")?;
                let (var, _) = self.name("a name for each item")?;
                let var2 = if self.eat(&Tok::Comma) { Some(self.name("a second name")?.0) } else { None };
                self.expect_word("in", "Write `for each item in list`")?;
                let iter = self.parse_expr()?;
                let body = self.parse_block("`for each`")?;
                StmtKind::ForEach { var, var2, iter, body }
            }
            "give" => {
                self.bump();
                let v = if matches!(self.peek(), Tok::Newline | Tok::Dedent | Tok::Eof) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.end_stmt()?;
                StmtKind::Give(v)
            }
            "fail" => {
                self.bump();
                let v = self.parse_expr()?;
                self.end_stmt()?;
                StmtKind::Fail(v)
            }
            "stop" | "skip" => {
                self.bump();
                self.end_stmt()?;
                if w == "stop" { StmtKind::Stop } else { StmtKind::Skip }
            }
            "show" => {
                self.bump();
                let mut items = vec![self.parse_expr()?];
                while self.eat(&Tok::Comma) {
                    items.push(self.parse_expr()?);
                }
                self.end_stmt()?;
                StmtKind::Show(items)
            }
            "check" => self.parse_check()?,
            "attempt" => {
                self.bump();
                let body = self.parse_block("`attempt`")?;
                self.expect_word(
                    "if",
                    "After an `attempt` block, write `if it fails` on the next line, at the same indentation",
                )?;
                self.expect_word("it", "Write `if it fails`")?;
                self.expect_word("fails", "Write `if it fails`")?;
                let err_name =
                    if self.eat_word("as") { self.name("a name for the problem")?.0 } else { "problem".into() };
                let handler = self.parse_block("`if it fails`")?;
                StmtKind::Attempt { body, err_name, handler }
            }
            "expect" => {
                self.bump();
                let e = self.parse_expr()?;
                self.end_stmt()?;
                StmtKind::Expect(e)
            }
            "window" => {
                self.bump();
                let title = self.parse_expr()?;
                let (width, height) = if self.eat(&Tok::Comma) {
                    self.expect_word("size", "Write `window \"My App\", size 400 by 300`")?;
                    let wd = self.parse_add()?;
                    self.expect_word("by", "Write `size 400 by 300`")?;
                    let ht = self.parse_add()?;
                    (wd, ht)
                } else {
                    (self.mk(ExprKind::Number(480), pos), self.mk(ExprKind::Number(360), pos))
                };
                self.window_depth += 1;
                let body = self.parse_block("`window`");
                self.window_depth -= 1;
                StmtKind::Window { title, width, height, body: body? }
            }
            "to" | "thing" | "choice" | "test" | "use" | "allow" => {
                return Err(Diag::new(
                    pos,
                    format!("`{w}` can only start a line at the top level of the file, not inside a block"),
                )
                .hint("Move it to the left edge, outside any `if`, loop or function"));
            }
            "else" => {
                return Err(Diag::new(pos, "This `else` has no `if` to belong to")
                    .hint("Put `else` at the same indentation as its `if`, right after the `if` block"));
            }
            "when" | "otherwise" => {
                return Err(Diag::new(pos, format!("`{w}` only goes inside a `check` block")));
            }
            _ if self.window_depth > 0 && UI_WORDS.contains(&w.as_str()) && self.ui_follows() => {
                StmtKind::Ui(self.parse_ui(&w)?)
            }
            _ => {
                let e = self.parse_expr()?;
                if *self.peek() == Tok::Assign {
                    return Err(Diag::new(pos, "To change a value, start the line with `set`")
                        .hint("Write `set name = value`; to make a new name use `let` (fixed) or `var` (changeable)"));
                }
                let is_call = matches!(
                    e.kind,
                    ExprKind::Call { .. } | ExprKind::Member { args: Some(_), .. } | ExprKind::Button(_)
                );
                if !is_call {
                    return Err(Diag::new(pos, "This line works out a value but doesn't do anything with it")
                        .hint("Use `show` to print it, or `let result = ...` to keep it"));
                }
                self.end_stmt()?;
                StmtKind::Call(e)
            }
        };
        Ok(Stmt { kind, pos })
    }

    fn ui_follows(&self) -> bool {
        !matches!(self.peek_at(1), Tok::Assign | Tok::Dot | Tok::LBracket | Tok::LParen)
    }

    fn parse_ui(&mut self, w: &str) -> Result<Ui, Diag> {
        self.bump();
        let ui = match w {
            "title" => Ui::Title(self.parse_expr()?),
            "text" => Ui::Text(self.parse_expr()?),
            "note" => Ui::Note(self.parse_expr()?),
            "progress" => Ui::Progress(self.parse_expr()?),
            "button" => {
                let label = self.parse_expr()?;
                if self.eat(&Tok::Arrow) {
                    let action = self.parse_stmt()?;
                    return Ok(Ui::Button { label, action: Some(Box::new(action)) });
                }
                Ui::Button { label, action: None }
            }
            "input" => {
                let target = self.parse_postfix()?;
                let hint = if self.eat(&Tok::Comma) { Some(self.parse_expr()?) } else { None };
                Ui::Input { target, hint }
            }
            "slider" => {
                let target = self.parse_postfix()?;
                self.expect_word("from", "Write `slider volume from 0 to 100`")?;
                let low = self.parse_add()?;
                self.expect_word("to", "Write `slider volume from 0 to 100`")?;
                let high = self.parse_add()?;
                Ui::Slider { target, low, high }
            }
            "checkbox" => {
                let label = self.parse_expr()?;
                self.expect(Tok::Comma, "Write `checkbox \"Dark mode\", dark`")?;
                let target = self.parse_postfix()?;
                Ui::Checkbox { label, target }
            }
            "row" => return Ok(Ui::Row(self.parse_block("`row`")?)),
            "column" => return Ok(Ui::Column(self.parse_block("`column`")?)),
            "card" => return Ok(Ui::Card(self.parse_block("`card`")?)),
            "divider" => Ui::Divider,
            _ => Ui::Space,
        };
        self.end_stmt()?;
        Ok(ui)
    }

    fn parse_check(&mut self) -> Result<StmtKind, Diag> {
        self.bump();
        let subject = self.parse_expr()?;
        self.expect(Tok::Newline, "After `check value`, put the `when` lines below it, indented")?;
        self.expect(Tok::Indent, "Indent the `when` lines under `check`")?;
        let mut arms = Vec::new();
        let mut otherwise = None;
        loop {
            while self.eat(&Tok::Newline) {}
            if self.eat(&Tok::Dedent) || *self.peek() == Tok::Eof {
                break;
            }
            let pos = self.pos();
            if self.eat_word("when") {
                let mut patterns = vec![self.parse_pattern()?];
                while self.eat(&Tok::Comma) {
                    patterns.push(self.parse_pattern()?);
                }
                let body = self.arm_body()?;
                arms.push(Arm { patterns, body, pos });
            } else if self.eat_word("otherwise") {
                if otherwise.is_some() {
                    return Err(Diag::new(pos, "This `check` already has an `otherwise`"));
                }
                otherwise = Some(self.arm_body()?);
            } else {
                return Err(Diag::new(pos, "Inside `check`, each line starts with `when` or `otherwise`")
                    .hint("Write `when 1 -> show \"one\"` or `otherwise -> show \"other\"`"));
            }
        }
        if arms.is_empty() {
            return Err(Diag::new(subject.pos, "This `check` has no `when` lines"));
        }
        Ok(StmtKind::Check { subject, arms, otherwise })
    }

    fn arm_body(&mut self) -> Result<Vec<Stmt>, Diag> {
        if self.eat(&Tok::Arrow) { Ok(vec![self.parse_stmt()?]) } else { self.parse_block("`when`") }
    }

    fn parse_pattern(&mut self) -> Result<Pattern, Diag> {
        let pos = self.pos();
        if self.eat_word("nothing") {
            return Ok(Pattern::Nothing);
        }
        if self.is_word("some") && *self.peek_at(1) == Tok::LParen {
            self.bump();
            self.bump();
            let (n, _) = self.name("a name for the value inside")?;
            self.expect(Tok::RParen, "Write `when some(value)`")?;
            return Ok(Pattern::Some(n));
        }
        if let Tok::Ident(s) = self.peek().clone()
            && s.chars().next().is_some_and(|c| c.is_uppercase())
        {
            self.bump();
            let mut binds = Vec::new();
            if self.eat(&Tok::LParen) {
                while *self.peek() != Tok::RParen {
                    binds.push(self.name("a name for the value inside")?.0);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "Close the option's names with `)`")?;
            }
            return Ok(Pattern::Variant { name: s, binds, pos });
        }
        let e = self.parse_range()?;
        if matches!(e.kind, ExprKind::Range { .. }) { Ok(Pattern::Range(e)) } else { Ok(Pattern::Value(e)) }
    }

    // --------------------------------------------------------------- expressions

    pub fn parse_expr(&mut self) -> Result<Expr, Diag> {
        self.parse_or()
    }

    fn bin(&mut self, op: BinOp, left: Expr, right: Expr, pos: Pos) -> Expr {
        self.mk(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, pos)
    }

    fn parse_or(&mut self) -> Result<Expr, Diag> {
        let mut l = self.parse_and()?;
        while self.is_word("or") {
            let pos = self.bump().pos;
            let r = self.parse_and()?;
            l = self.bin(BinOp::Or, l, r, pos);
        }
        Ok(l)
    }

    fn parse_and(&mut self) -> Result<Expr, Diag> {
        let mut l = self.parse_not()?;
        while self.is_word("and") {
            let pos = self.bump().pos;
            let r = self.parse_not()?;
            l = self.bin(BinOp::And, l, r, pos);
        }
        Ok(l)
    }

    fn parse_not(&mut self) -> Result<Expr, Diag> {
        if self.is_word("not") {
            let pos = self.bump().pos;
            let e = self.parse_not()?;
            return Ok(self.mk(ExprKind::Unary { op: UnOp::Not, expr: Box::new(e) }, pos));
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Result<Expr, Diag> {
        let l = self.parse_range()?;
        let pos = self.pos();
        let op = if self.is_word("is") {
            self.bump();
            if self.eat_word("not") { Some(BinOp::Ne) } else { Some(BinOp::Eq) }
        } else {
            let op = match self.peek() {
                Tok::Lt => Some(BinOp::Lt),
                Tok::Gt => Some(BinOp::Gt),
                Tok::Le => Some(BinOp::Le),
                Tok::Ge => Some(BinOp::Ge),
                _ => None,
            };
            if op.is_some() {
                self.bump();
            }
            op
        };
        if let Some(op) = op {
            let r = self.parse_range()?;
            if matches!(self.peek(), Tok::Lt | Tok::Gt | Tok::Le | Tok::Ge) || self.is_word("is") {
                return Err(Diag::new(self.pos(), "Compare two values at a time")
                    .hint("Join comparisons with `and`, like `if 0 < x and x < 10`"));
            }
            return Ok(self.bin(op, l, r, pos));
        }
        Ok(l)
    }

    fn parse_range(&mut self) -> Result<Expr, Diag> {
        let l = self.parse_add()?;
        let inclusive = if self.is_word("to") {
            true
        } else if self.is_word("until") {
            false
        } else {
            return Ok(l);
        };
        let pos = self.bump().pos;
        let r = self.parse_add()?;
        Ok(self.mk(ExprKind::Range { start: Box::new(l), end: Box::new(r), inclusive }, pos))
    }

    fn parse_add(&mut self) -> Result<Expr, Diag> {
        let mut l = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            let pos = self.bump().pos;
            let r = self.parse_mul()?;
            l = self.bin(op, l, r, pos);
        }
        Ok(l)
    }

    fn parse_mul(&mut self) -> Result<Expr, Diag> {
        let mut l = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Rem,
                _ => break,
            };
            let pos = self.bump().pos;
            let r = self.parse_unary()?;
            l = self.bin(op, l, r, pos);
        }
        Ok(l)
    }

    fn parse_unary(&mut self) -> Result<Expr, Diag> {
        if *self.peek() == Tok::Minus {
            let pos = self.bump().pos;
            let e = self.parse_unary()?;
            return Ok(self.mk(ExprKind::Unary { op: UnOp::Neg, expr: Box::new(e) }, pos));
        }
        self.parse_postfix()
    }

    fn parse_args(&mut self) -> Result<Vec<Arg>, Diag> {
        self.expect(Tok::LParen, "")?;
        let saved = self.lambda_ok;
        self.lambda_ok = true;
        let mut args = Vec::new();
        while *self.peek() != Tok::RParen {
            let name = if matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::Colon {
                let (n, _) = self.name("an input name")?;
                self.bump();
                Some(n)
            } else {
                None
            };
            let value = self.parse_expr()?;
            args.push(Arg { name, value });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.lambda_ok = saved;
        self.expect(Tok::RParen, "Close the call with `)`, and separate inputs with `,`")?;
        Ok(args)
    }

    fn parse_postfix(&mut self) -> Result<Expr, Diag> {
        let mut e = self.parse_primary()?;
        loop {
            match self.peek() {
                Tok::LParen => {
                    let pos = self.pos();
                    let args = self.parse_args()?;
                    e = self.mk(ExprKind::Call { callee: Box::new(e), args }, pos);
                }
                Tok::Dot => {
                    let pos = self.bump().pos;
                    let (name, _) = self.any_word("a field or action name after `.`")?;
                    let args = if *self.peek() == Tok::LParen { Some(self.parse_args()?) } else { None };
                    e = self.mk(ExprKind::Member { recv: Box::new(e), name, args }, pos);
                }
                Tok::LBracket => {
                    let pos = self.bump().pos;
                    let saved = self.lambda_ok;
                    self.lambda_ok = false;
                    let index = self.parse_expr()?;
                    self.lambda_ok = saved;
                    self.expect(Tok::RBracket, "Close the index with `]`")?;
                    e = self.mk(ExprKind::Index { recv: Box::new(e), index: Box::new(index) }, pos);
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn parse_text(&mut self, parts: Vec<RawPart>) -> Result<Vec<TextPart>, Diag> {
        let mut out = Vec::new();
        for p in parts {
            match p {
                RawPart::Lit(s) => out.push(TextPart::Lit(s)),
                RawPart::Code(src, pos) => {
                    let toks = lexer::lex_expr(&src, pos)?;
                    let mut sub = Parser { toks, i: 0, ids: &mut *self.ids, window_depth: 0, lambda_ok: false };
                    let e = sub.parse_expr()?;
                    if *sub.peek() != Tok::Eof {
                        return Err(Diag::new(sub.pos(), "Only one value fits inside `{...}` in text"));
                    }
                    out.push(TextPart::Code(e));
                }
            }
        }
        Ok(out)
    }

    fn parse_primary(&mut self) -> Result<Expr, Diag> {
        let pos = self.pos();
        let t = self.peek().clone();
        match t {
            Tok::Int(n) => {
                self.bump();
                Ok(self.mk(ExprKind::Number(n), pos))
            }
            Tok::Dec(n) => {
                self.bump();
                Ok(self.mk(ExprKind::Decimal(n), pos))
            }
            Tok::Text(parts) => {
                self.bump();
                let parts = self.parse_text(parts)?;
                Ok(self.mk(ExprKind::Text(parts), pos))
            }
            Tok::LParen => {
                self.bump();
                let saved = self.lambda_ok;
                self.lambda_ok = false;
                let e = self.parse_expr()?;
                self.lambda_ok = saved;
                self.expect(Tok::RParen, "Close the bracket with `)`")?;
                Ok(e)
            }
            Tok::LBracket => {
                self.bump();
                let mut items = Vec::new();
                while *self.peek() != Tok::RBracket {
                    items.push(self.parse_expr()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBracket, "Close the list with `]`, and separate items with `,`")?;
                Ok(self.mk(ExprKind::List(items), pos))
            }
            Tok::LBrace => {
                self.bump();
                let mut entries = Vec::new();
                while *self.peek() != Tok::RBrace {
                    let k = self.parse_expr()?;
                    self.expect(Tok::Colon, "Map entries are written `key: value`")?;
                    let v = self.parse_expr()?;
                    entries.push((k, v));
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBrace, "Close the map with `}`, and separate entries with `,`")?;
                Ok(self.mk(ExprKind::Map(entries), pos))
            }
            Tok::Ident(s) => match s.as_str() {
                "yes" => {
                    self.bump();
                    Ok(self.mk(ExprKind::Bool(true), pos))
                }
                "no" => {
                    self.bump();
                    Ok(self.mk(ExprKind::Bool(false), pos))
                }
                "nothing" => {
                    self.bump();
                    Ok(self.mk(ExprKind::Nothing, pos))
                }
                "me" => {
                    self.bump();
                    Ok(self.mk(ExprKind::Me, pos))
                }
                "button" if self.window_depth > 0 => {
                    self.bump();
                    let label = self.parse_postfix()?;
                    Ok(self.mk(ExprKind::Button(Box::new(label)), pos))
                }
                w if RESERVED.contains(&w) => {
                    let d = Diag::new(pos, format!("I expected a value here, but found the special word `{w}`"));
                    Err(match reserved_hint(w) {
                        Some(h) => d.hint(h),
                        None => d,
                    })
                }
                _ => {
                    self.bump();
                    if *self.peek() == Tok::ColonColon {
                        let mut segs = vec![s];
                        while self.eat(&Tok::ColonColon) {
                            segs.push(self.any_word("a name after `::`")?.0);
                        }
                        return Ok(self.mk(ExprKind::Path(segs), pos));
                    }
                    if self.lambda_ok && *self.peek() == Tok::Arrow {
                        self.bump();
                        let saved = self.lambda_ok;
                        self.lambda_ok = false;
                        let body = self.parse_expr()?;
                        self.lambda_ok = saved;
                        return Ok(self.mk(ExprKind::Lambda { param: s, body: Box::new(body) }, pos));
                    }
                    Ok(self.mk(ExprKind::Ident(s), pos))
                }
            },
            other => Err(Diag::new(
                pos,
                format!("I expected a value here (like a number, some text or a name), but found {}", describe(&other)),
            )),
        }
    }
}
