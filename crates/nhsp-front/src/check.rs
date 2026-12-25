//! The checker: finds mistakes before any Rust is written, and records what
//! the code generator needs (types, which calls can fail, conversions).

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ast::*;
use crate::diag::{Diag, closest};
use crate::types::{Ty, compatible, merge};

#[derive(Debug, Clone)]
pub struct FnSig {
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
    pub can_fail: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ThingInfo {
    pub fields: Vec<(String, Ty)>,
    pub methods: HashMap<String, FnSig>,
    pub mutating: HashSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ChoiceInfo {
    pub variants: Vec<(String, Vec<Ty>)>,
}

#[derive(Debug, Clone)]
pub enum CallKind {
    /// `order[i]` is the index of the argument that fills input `i`.
    User {
        order: Vec<usize>,
    },
    Builtin(String),
    Variant {
        choice: String,
    },
    ThingNew {
        order: Vec<usize>,
    },
    Rust,
    C {
        module: String,
    },
}

#[derive(Debug, Clone)]
pub enum MemberKind {
    Field,
    Method { mutates: bool, order: Vec<usize> },
    Builtin { key: String, mutates: bool },
    Python { module: String },
    Raw,
}

#[derive(Debug, Clone)]
pub struct CLib {
    pub module: String,
    pub lib: String,
    pub funcs: Vec<(String, FnSig)>,
}

#[derive(Debug, Default)]
pub struct Info {
    pub types: HashMap<u32, Ty>,
    pub to_decimal: HashSet<u32>,
    pub wrap_some: HashSet<u32>,
    pub calls: HashMap<u32, CallKind>,
    pub members: HashMap<u32, MemberKind>,
    pub propagate: HashSet<u32>,
    pub let_types: HashMap<u32, Ty>,
    pub fns: HashMap<String, FnSig>,
    pub things: HashMap<String, ThingInfo>,
    pub choices: HashMap<String, ChoiceInfo>,
    pub variant_of: HashMap<String, String>,
    pub features: BTreeSet<String>,
    pub c_libs: Vec<CLib>,
    pub c_fns: HashMap<String, (String, FnSig)>,
    pub rust_deps: Vec<(String, String)>,
    pub python_aliases: HashMap<String, String>,
    pub trusted: Vec<String>,
    pub has_tests: bool,
    /// `check` statements (by subject id) whose `when` lines cover every case.
    pub exhaustive: HashSet<u32>,
}

impl Info {
    pub fn ty(&self, e: &Expr) -> Ty {
        self.types.get(&e.id).cloned().unwrap_or(Ty::Unknown)
    }
}

pub const PERMISSIONS: &[&str] = &["files", "network", "run", "environment", "python", "c"];

const MUT_BUILTINS: &[&str] = &["add", "remove", "insert", "clear", "sort", "set"];

const RUST_NAMES: &[&str] = &["String", "Vec", "Option", "Some", "None", "Result", "Ok", "Err", "Box", "Self", "Fn"];

/// Built-in actions anyone can call, with their inputs, result, whether they
/// can fail, and the permission they need.
pub fn builtin_names() -> &'static [&'static str] {
    &[
        "ask",
        "to_text",
        "some",
        "min",
        "max",
        "abs",
        "random",
        "random_decimal",
        "wait",
        "now",
        "today",
        "read_file",
        "write_file",
        "append_file",
        "file_exists",
        "list_files",
        "delete_file",
        "fetch",
        "run_command",
        "env",
        "arguments",
        "exit",
        "sqrt",
        "round",
        "pi",
    ]
}

struct Builtin {
    params: Vec<Ty>,
    ret: Ty,
    can_fail: bool,
    perm: Option<&'static str>,
    feature: Option<&'static str>,
}

fn builtin_table(n: &str) -> Option<Builtin> {
    use Ty::*;
    let b = |params: Vec<Ty>, ret: Ty| Builtin { params, ret, can_fail: false, perm: None, feature: None };
    let f = |params: Vec<Ty>, ret: Ty, perm: &'static str| Builtin {
        params,
        ret,
        can_fail: true,
        perm: Some(perm),
        feature: None,
    };
    Some(match n {
        "random" => b(vec![Number, Number], Number),
        "random_decimal" => b(vec![], Decimal),
        "wait" => b(vec![Decimal], Unit),
        "now" => b(vec![], Decimal),
        "today" => b(vec![], Text),
        "read_file" => f(vec![Text], Text, "files"),
        "write_file" | "append_file" => f(vec![Text, Text], Unit, "files"),
        "file_exists" => Builtin { perm: Some("files"), ..b(vec![Text], Bool) },
        "list_files" => f(vec![Text], List(Box::new(Text)), "files"),
        "delete_file" => f(vec![Text], Unit, "files"),
        "fetch" => Builtin { feature: Some("net"), ..f(vec![Text], Text, "network") },
        "run_command" => f(vec![Text], Text, "run"),
        "env" => Builtin { perm: Some("environment"), ..b(vec![Text], Maybe(Box::new(Text))) },
        "arguments" => b(vec![], List(Box::new(Text))),
        "exit" => b(vec![Number], Unit),
        "sqrt" => b(vec![Decimal], Decimal),
        "round" => b(vec![Decimal], Number),
        "pi" => b(vec![], Decimal),
        _ => return None,
    })
}

/// Names of the actions each type has, for suggestions.
fn method_names(t: &Ty) -> &'static [&'static str] {
    match t {
        Ty::Text => &[
            "length",
            "upper",
            "lower",
            "trim",
            "reversed",
            "is_empty",
            "contains",
            "starts_with",
            "ends_with",
            "split",
            "replace",
            "to_number",
            "to_decimal",
            "characters",
            "lines",
            "words",
            "repeat",
            "to_text",
        ],
        Ty::List(_) => &[
            "length", "is_empty", "add", "remove", "insert", "clear", "sort", "first", "last", "contains", "index_of",
            "sum", "average", "max", "min", "sorted", "reversed", "join", "take", "skip", "map", "keep", "any", "all",
            "count", "find", "to_text",
        ],
        Ty::Map(..) => &["length", "is_empty", "get", "set", "has", "remove", "keys", "values", "to_text"],
        Ty::Number => &["to_text", "to_decimal", "abs", "pow", "is_even", "is_odd"],
        Ty::Decimal => &["to_text", "round", "floor", "ceil", "sqrt", "abs", "pow", "round_to"],
        Ty::Maybe(_) => &["or", "is_something", "is_nothing", "to_text"],
        Ty::Dynamic => &["to_number", "to_decimal", "to_text", "to_list", "get"],
        _ => &["to_text"],
    }
}

struct Var {
    ty: Ty,
    mutable: bool,
    is_param: bool,
}

#[derive(Clone, Default)]
struct Ctx {
    in_fn: bool,
    ret: Option<Ty>,
    can_fail: bool,
    method_of: Option<String>,
    loop_depth: u32,
    in_window: bool,
    in_closure: bool,
    in_test: bool,
    fn_name: String,
}

pub fn check(p: &Program) -> Result<Info, Vec<Diag>> {
    let mut c = Checker {
        info: Info::default(),
        scopes: vec![HashMap::new()],
        errors: Vec::new(),
        allows: HashSet::new(),
        ctx: Ctx::default(),
        decimal_ranges: HashSet::new(),
    };
    c.run(p);
    if c.errors.is_empty() {
        Ok(c.info)
    } else {
        let mut errs = c.errors;
        errs.sort_by_key(|d| (d.pos.line, d.pos.col));
        errs.dedup_by(|a, b| a.pos == b.pos);
        errs.truncate(12);
        Err(errs)
    }
}

/// The variable (or `me`) at the start of a place like `shop.items[0]`.
pub fn place_root(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Ident(_) | ExprKind::Me => Some(e),
        ExprKind::Member { recv, args: None, .. } => place_root(recv),
        ExprKind::Index { recv, .. } => place_root(recv),
        _ => None,
    }
}

struct Checker {
    info: Info,
    scopes: Vec<HashMap<String, Var>>,
    errors: Vec<Diag>,
    allows: HashSet<String>,
    ctx: Ctx,
    decimal_ranges: HashSet<u32>,
}

impl Checker {
    fn err(&mut self, d: Diag) {
        self.errors.push(d);
    }

    // ------------------------------------------------------------ declarations

    fn run(&mut self, p: &Program) {
        for (w, pos) in &p.allows {
            if PERMISSIONS.contains(&w.as_str()) {
                self.allows.insert(w.clone());
            } else {
                self.err(
                    Diag::new(*pos, format!("`{w}` isn't a permission NHSP knows"))
                        .hint("The permissions are: files, network, run, environment, python, c"),
                );
            }
        }
        for u in &p.uses {
            match u {
                Use::Rust { name, version, pos } => {
                    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                        self.err(Diag::new(*pos, format!("\"{name}\" isn't a valid Rust crate name")));
                    }
                    self.info.rust_deps.push((name.clone(), version.clone()));
                    self.info.trusted.push(format!("Rust crate \"{name}\""));
                }
                Use::Python { module, alias, pos } => {
                    if !self.allows.contains("python") {
                        self.err(
                            Diag::new(*pos, "Using Python code needs permission")
                                .hint("Add `allow python` at the top of the file"),
                        );
                    }
                    self.info.features.insert("python".into());
                    self.info.python_aliases.insert(alias.clone(), module.clone());
                    self.info.trusted.push(format!("Python module \"{module}\""));
                }
                Use::C { lib, funcs, pos } => {
                    if !self.allows.contains("c") {
                        self.err(Diag::new(*pos, "Using a C library needs permission")
                            .hint("Add `allow c` at the top of the file. C code isn't checked for safety, so only use libraries you trust"));
                    }
                    let module = format!(
                        "nhsp_c_{}",
                        lib.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>()
                    );
                    let mut fs = Vec::new();
                    for f in funcs {
                        let sig = self.sig(f);
                        for (_, t) in sig.params.iter().chain(std::iter::once(&(String::new(), sig.ret.clone()))) {
                            if !matches!(t, Ty::Number | Ty::Decimal | Ty::Bool | Ty::Unit) {
                                self.err(Diag::new(
                                    f.pos,
                                    "C functions can only take and give Number, Decimal or Bool for now",
                                ));
                                break;
                            }
                        }
                        if f.can_fail {
                            self.err(Diag::new(f.pos, "C functions can't be marked `can fail`"));
                        }
                        self.info.c_fns.insert(f.name.clone(), (module.clone(), sig.clone()));
                        fs.push((f.name.clone(), sig));
                    }
                    self.info.c_libs.push(CLib { module, lib: lib.clone(), funcs: fs });
                    self.info.trusted.push(format!("C library \"{lib}\""));
                }
                Use::File { pos, .. } => {
                    self.err(Diag::new(*pos, "`use file` is only understood when building with the `nhsp` command"));
                }
            }
        }

        // Names of things and choices first, so fields can refer to each other.
        for item in &p.items {
            match item {
                Item::Thing(t) => {
                    self.check_type_name(&t.name, t.pos);
                    if self.info.things.contains_key(&t.name) || self.info.choices.contains_key(&t.name) {
                        self.err(Diag::new(t.pos, format!("There are two kinds called `{}`", t.name)));
                    }
                    self.info.things.insert(t.name.clone(), ThingInfo::default());
                }
                Item::Choice(c) => {
                    self.check_type_name(&c.name, c.pos);
                    if self.info.things.contains_key(&c.name) || self.info.choices.contains_key(&c.name) {
                        self.err(Diag::new(c.pos, format!("There are two kinds called `{}`", c.name)));
                    }
                    self.info.choices.insert(c.name.clone(), ChoiceInfo::default());
                    for v in &c.variants {
                        self.check_type_name(&v.name, v.pos);
                        if let Some(other) = self.info.variant_of.get(&v.name) {
                            let other = other.clone();
                            self.err(
                                Diag::new(v.pos, format!("The option `{}` is already used by `{other}`", v.name))
                                    .hint("Each option name must be unique across all choices"),
                            );
                        }
                        self.info.variant_of.insert(v.name.clone(), c.name.clone());
                    }
                }
                _ => {}
            }
        }
        for item in &p.items {
            match item {
                Item::Thing(t) => {
                    let mut fields: Vec<(String, Ty)> = Vec::new();
                    for (n, te, fpos) in &t.fields {
                        if fields.iter().any(|(f, _)| f == n) {
                            self.err(Diag::new(*fpos, format!("`{}` has two fields called `{n}`", t.name)));
                        }
                        let ty = self.resolve_type(te);
                        if ty == Ty::Thing(t.name.clone()) || ty == Ty::Maybe(Box::new(Ty::Thing(t.name.clone()))) {
                            self.err(
                                Diag::new(*fpos, format!("A {} can't hold another {} directly", t.name, t.name))
                                    .hint(format!("Use a list instead: `{n}: List of {}`", t.name)),
                            );
                        }
                        fields.push((n.clone(), ty));
                    }
                    let mut methods = HashMap::new();
                    for m in &t.methods {
                        if fields.iter().any(|(f, _)| f == &m.name) || methods.contains_key(&m.name) {
                            self.err(Diag::new(
                                m.pos,
                                format!("`{}` already has something called `{}`", t.name, m.name),
                            ));
                        }
                        methods.insert(m.name.clone(), self.sig(m));
                    }
                    let info = self.info.things.get_mut(&t.name).unwrap();
                    info.fields = fields;
                    info.methods = methods;
                }
                Item::Choice(c) => {
                    let mut variants = Vec::new();
                    for v in &c.variants {
                        let tys: Vec<Ty> = v.fields.iter().map(|(_, te)| self.resolve_type(te)).collect();
                        variants.push((v.name.clone(), tys));
                    }
                    self.info.choices.get_mut(&c.name).unwrap().variants = variants;
                }
                _ => {}
            }
        }
        for item in &p.items {
            if let Item::Func(f) = item {
                if builtin_names().contains(&f.name.as_str()) {
                    self.err(
                        Diag::new(f.pos, format!("`{}` is already a built-in action", f.name))
                            .hint("Pick another name for your function"),
                    );
                }
                if self.info.fns.contains_key(&f.name) || self.info.c_fns.contains_key(&f.name) {
                    self.err(Diag::new(f.pos, format!("There are two functions called `{}`", f.name)));
                }
                if self.info.things.contains_key(&f.name) || self.info.variant_of.contains_key(&f.name) {
                    self.err(Diag::new(f.pos, format!("`{}` is already the name of a kind", f.name)));
                }
                let sig = self.sig(f);
                self.info.fns.insert(f.name.clone(), sig);
            }
        }
        self.find_mutating(p);

        for item in &p.items {
            match item {
                Item::Func(f) => self.check_fn(f, None),
                Item::Thing(t) => {
                    for m in &t.methods {
                        self.check_fn(m, Some(t.name.clone()));
                    }
                }
                Item::Test(t) => {
                    self.info.has_tests = true;
                    self.ctx = Ctx {
                        in_fn: false,
                        can_fail: true,
                        in_test: true,
                        fn_name: "this test".into(),
                        ..Ctx::default()
                    };
                    self.scopes = vec![HashMap::new()];
                    self.stmts(&t.body);
                }
                Item::Choice(_) => {}
            }
        }
        self.ctx = Ctx { can_fail: true, fn_name: "the main program".into(), ..Ctx::default() };
        self.scopes = vec![HashMap::new()];
        for s in &p.main {
            self.stmt(s);
        }
    }

    fn check_type_name(&mut self, n: &str, pos: Pos) {
        if RUST_NAMES.contains(&n) || ["Number", "Decimal", "Text", "Bool", "List", "Map", "Maybe"].contains(&n) {
            self.err(Diag::new(pos, format!("`{n}` is already used by the language, so pick another name")));
        }
    }

    fn resolve_type(&mut self, te: &TypeExpr) -> Ty {
        match te {
            TypeExpr::Named(n, pos) => match n.as_str() {
                "Number" => Ty::Number,
                "Decimal" => Ty::Decimal,
                "Text" => Ty::Text,
                "Bool" => Ty::Bool,
                _ if self.info.things.contains_key(n) => Ty::Thing(n.clone()),
                _ if self.info.choices.contains_key(n) => Ty::Choice(n.clone()),
                _ => {
                    let hint = match n.as_str() {
                        "Int" | "Integer" | "int" | "i32" | "i64" | "number" => {
                            "Whole numbers are called `Number`".to_string()
                        }
                        "Float" | "Double" | "float" | "f64" | "decimal" => {
                            "Numbers with a point are called `Decimal`".to_string()
                        }
                        "String" | "Str" | "string" | "str" | "text" => "Text is called `Text`".to_string(),
                        "Boolean" | "bool" | "boolean" => "Yes/no values are called `Bool`".to_string(),
                        _ => {
                            let mut all: Vec<&str> = vec!["Number", "Decimal", "Text", "Bool"];
                            all.extend(self.info.things.keys().map(|s| s.as_str()));
                            all.extend(self.info.choices.keys().map(|s| s.as_str()));
                            match closest(n, all.into_iter()) {
                                Some(s) => format!("Did you mean `{s}`?"),
                                None => "The types are Number, Decimal, Text, Bool, List of ..., Map of ... to ..., Maybe ..., or a `thing`/`choice` you made".into(),
                            }
                        }
                    };
                    self.err(Diag::new(*pos, format!("I don't know the type `{n}`")).hint(hint));
                    Ty::Unknown
                }
            },
            TypeExpr::List(t) => Ty::List(Box::new(self.resolve_type(t))),
            TypeExpr::Maybe(t) => Ty::Maybe(Box::new(self.resolve_type(t))),
            TypeExpr::Map(k, v) => {
                let kt = self.resolve_type(k);
                if !matches!(kt, Ty::Number | Ty::Text | Ty::Bool | Ty::Unknown) {
                    let pos = match &**k {
                        TypeExpr::Named(_, p) => *p,
                        _ => Pos::default(),
                    };
                    self.err(Diag::new(pos, "Map keys must be Number, Text or Bool"));
                }
                Ty::Map(Box::new(kt), Box::new(self.resolve_type(v)))
            }
        }
    }

    fn sig(&mut self, f: &Func) -> FnSig {
        let mut params: Vec<(String, Ty)> = Vec::new();
        for p in &f.params {
            if params.iter().any(|(n, _)| n == &p.name) {
                self.err(Diag::new(p.pos, format!("Two inputs are called `{}`", p.name)));
            }
            params.push((p.name.clone(), self.resolve_type(&p.ty)));
        }
        let ret = f.ret.as_ref().map(|t| self.resolve_type(t)).unwrap_or(Ty::Unit);
        FnSig { params, ret, can_fail: f.can_fail }
    }

    fn find_mutating(&mut self, p: &Program) {
        loop {
            let mut changed = false;
            let all_mut: HashSet<String> = self.info.things.values().flat_map(|t| t.mutating.iter().cloned()).collect();
            for item in &p.items {
                if let Item::Thing(t) = item {
                    for m in &t.methods {
                        if self.info.things[&t.name].mutating.contains(&m.name) {
                            continue;
                        }
                        if body_mutates(&m.body, &all_mut) {
                            self.info.things.get_mut(&t.name).unwrap().mutating.insert(m.name.clone());
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Does this block always end with `give`, `fail` or an endless loop?
    fn always_exits(&self, stmts: &[Stmt]) -> bool {
        match stmts.last().map(|s| &s.kind) {
            Some(StmtKind::Give(_)) | Some(StmtKind::Fail(_)) => true,
            Some(StmtKind::If { then, elifs, els: Some(els), .. }) => {
                self.always_exits(then) && elifs.iter().all(|(_, b)| self.always_exits(b)) && self.always_exits(els)
            }
            Some(StmtKind::Check { subject, arms, otherwise }) => {
                let covered = match otherwise {
                    Some(o) => self.always_exits(o),
                    None => self.info.exhaustive.contains(&subject.id),
                };
                covered && arms.iter().all(|a| self.always_exits(&a.body))
            }
            Some(StmtKind::Repeat { count: None, body }) => {
                let mut has_stop = false;
                walk_stmts(body, &mut |s| {
                    if matches!(s.kind, StmtKind::Stop) {
                        has_stop = true
                    }
                });
                !has_stop
            }
            _ => false,
        }
    }

    fn check_fn(&mut self, f: &Func, method_of: Option<String>) {
        let sig = match &method_of {
            Some(t) => self.info.things[t].methods[&f.name].clone(),
            None => self.info.fns[&f.name].clone(),
        };
        self.ctx = Ctx {
            in_fn: true,
            ret: if sig.ret == Ty::Unit { None } else { Some(sig.ret.clone()) },
            can_fail: sig.can_fail,
            method_of,
            fn_name: format!("`{}`", f.name),
            ..Ctx::default()
        };
        self.scopes = vec![HashMap::new()];
        for (p, (n, t)) in f.params.iter().zip(sig.params.iter()) {
            self.declare(n, t.clone(), false, true, p.pos);
        }
        self.stmts(&f.body);
        if sig.ret != Ty::Unit && !self.always_exits(&f.body) {
            self.err(
                Diag::new(
                    f.pos,
                    format!(
                        "`{}` says it gives back {}, but it can reach its end without `give`",
                        f.name,
                        sig.ret.name()
                    ),
                )
                .hint("Add a `give ...` line at the end (or in every branch)"),
            );
        }
    }

    // ---------------------------------------------------------------- variables

    fn lookup(&self, name: &str) -> Option<&Var> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    fn declare(&mut self, name: &str, ty: Ty, mutable: bool, is_param: bool, pos: Pos) {
        if self.lookup(name).is_some() {
            self.err(Diag::new(pos, format!("`{name}` already exists here")).hint(format!(
                "To change it, write `set {name} = ...` (it must be made with `var`). To keep both, pick a new name"
            )));
        } else if self.info.fns.contains_key(name) || builtin_names().contains(&name) {
            self.err(Diag::new(pos, format!("`{name}` is already the name of an action")).hint("Pick another name"));
        }
        self.scopes.last_mut().unwrap().insert(name.to_string(), Var { ty, mutable, is_param });
    }

    fn refine(&mut self, target: &Expr, ty: &Ty) {
        if let ExprKind::Ident(n) = &target.kind {
            for s in self.scopes.iter_mut().rev() {
                if let Some(v) = s.get_mut(n) {
                    if v.ty.has_unknown() {
                        v.ty = merge(&v.ty, ty);
                    }
                    return;
                }
            }
        }
    }

    fn stmts(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashMap::new());
        for s in stmts {
            self.stmt(s);
        }
        self.scopes.pop();
    }

    fn require_place(&mut self, e: &Expr) {
        match place_root(e).map(|r| &r.kind) {
            None => self.err(
                Diag::new(e.pos, "This value can't be changed")
                    .hint("Only variables made with `var`, their fields and their list items can change"),
            ),
            Some(ExprKind::Ident(n)) => {
                let n = n.clone();
                match self.lookup(&n) {
                    Some(v) if v.mutable => {}
                    Some(v) if v.is_param => self.err(
                        Diag::new(e.pos, format!("`{n}` is an input, and inputs can't be changed"))
                            .hint(format!("Make a changeable copy first: `var my_{n} = {n}`")),
                    ),
                    Some(_) => self.err(
                        Diag::new(e.pos, format!("`{n}` was made with `let`, so it can't change"))
                            .hint(format!("Make it with `var {n} = ...` instead")),
                    ),
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn need_fail(&mut self, e: &Expr, what: &str) {
        if self.ctx.can_fail {
            self.info.propagate.insert(e.id);
        } else {
            let hint = if self.ctx.in_window || self.ctx.method_of.is_none() && !self.ctx.in_fn {
                "Wrap it in `attempt` ... `if it fails` ...".to_string()
            } else {
                format!(
                    "Wrap it in `attempt` ... `if it fails`, or add `, can fail` to the header of {}",
                    self.ctx.fn_name
                )
            };
            self.err(
                Diag::new(
                    e.pos,
                    format!("{what} can fail, so it must be inside `attempt` or an action marked `can fail`"),
                )
                .hint(hint),
            );
        }
    }

    fn mismatch(&mut self, pos: Pos, expected: &Ty, actual: &Ty, what: &str) {
        let mut d = Diag::new(pos, format!("{what} should be {}, but this is {}", expected.name(), actual.name()));
        d = match (expected, actual) {
            (Ty::Text, Ty::Number | Ty::Decimal) => d.hint("Turn it into text with `.to_text`"),
            (Ty::Number, Ty::Text) | (Ty::Decimal, Ty::Text) => {
                d.hint("Turn text into a number with `.to_number` (it gives a Maybe, so add `.or(0)`)")
            }
            (Ty::Number, Ty::Decimal) => {
                d.hint("Turn a Decimal into a whole Number with `.round`, `.floor` or `.ceil`")
            }
            (t, Ty::Maybe(inner)) if compatible(t, inner) => {
                d.hint("This might be nothing; give a fallback with `.or(...)` or use `check`")
            }
            _ => d,
        };
        self.err(d);
    }

    fn cond(&mut self, e: &Expr, what: &str) {
        let t = self.expr(e, Some(&Ty::Bool));
        if !compatible(&Ty::Bool, &t) {
            self.err(
                Diag::new(e.pos, format!("The condition after `{what}` must be yes or no, but this is {}", t.name()))
                    .hint("Compare it, like `count > 0` or `name is \"Ram\"`"),
            );
        }
    }

    // ---------------------------------------------------------------- statements

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable, ty, value } => {
                let ann = ty.as_ref().map(|t| self.resolve_type(t));
                let vt = self.expr(value, ann.as_ref());
                if vt == Ty::Unit {
                    self.err(Diag::new(
                        value.pos,
                        format!("This doesn't give back a value, so nothing can be stored in `{name}`"),
                    ));
                }
                let final_ty = match ann {
                    Some(a) => {
                        if !compatible(&a, &vt) {
                            self.mismatch(value.pos, &a, &vt, &format!("`{name}`"));
                        }
                        self.info.let_types.insert(value.id, a.clone());
                        a
                    }
                    None => vt,
                };
                self.declare(name, final_ty, *mutable, false, s.pos);
            }
            StmtKind::Set { target, value } => {
                let tt = self.expr(target, None);
                self.require_place(target);
                let vt = self.expr(value, Some(&tt));
                if !compatible(&tt, &vt) {
                    self.mismatch(value.pos, &tt, &vt, "The new value");
                } else {
                    self.refine(target, &vt);
                }
            }
            StmtKind::Call(e) => {
                self.expr(e, None);
            }
            StmtKind::Show(es) => {
                for e in es {
                    if self.expr(e, None) == Ty::Unit {
                        self.err(Diag::new(e.pos, "This doesn't give back a value to show"));
                    }
                }
            }
            StmtKind::If { cond, then, elifs, els } => {
                self.cond(cond, "if");
                self.stmts(then);
                for (c, b) in elifs {
                    self.cond(c, "else if");
                    self.stmts(b);
                }
                if let Some(b) = els {
                    self.stmts(b);
                }
            }
            StmtKind::While { cond, body } => {
                self.cond(cond, "while");
                self.ctx.loop_depth += 1;
                self.stmts(body);
                self.ctx.loop_depth -= 1;
            }
            StmtKind::Repeat { count, body } => {
                if let Some(c) = count {
                    let t = self.expr(c, Some(&Ty::Number));
                    if !compatible(&Ty::Number, &t) {
                        self.mismatch(c.pos, &Ty::Number, &t, "The number of repeats");
                    }
                }
                self.ctx.loop_depth += 1;
                self.stmts(body);
                self.ctx.loop_depth -= 1;
            }
            StmtKind::ForEach { var, var2, iter, body } => {
                let it = self.expr(iter, None);
                if self.decimal_ranges.contains(&iter.id) {
                    self.err(
                        Diag::new(iter.pos, "Counting loops need whole numbers")
                            .hint("Use whole numbers, like `for each i in 1 to 10`"),
                    );
                }
                let (t1, t2) = match &it {
                    Ty::List(t) => ((**t).clone(), None),
                    Ty::Range => (Ty::Number, None),
                    Ty::Map(k, v) => ((**k).clone(), Some((**v).clone())),
                    Ty::Text => (Ty::Text, None),
                    Ty::Unknown => (Ty::Unknown, None),
                    Ty::Dynamic => (Ty::Dynamic, None),
                    other => {
                        self.err(
                            Diag::new(iter.pos, format!("I can't loop over {}", other.name()))
                                .hint("Loop over a list, a map, some text or a range like `1 to 10`"),
                        );
                        (Ty::Unknown, None)
                    }
                };
                if var2.is_some() && t2.is_none() {
                    self.err(
                        Diag::new(s.pos, "Two names only work when looping over a Map")
                            .hint("Write `for each key, value in prices`"),
                    );
                }
                self.scopes.push(HashMap::new());
                self.declare(var, t1, false, false, s.pos);
                if let Some(v2) = var2 {
                    self.declare(v2, t2.unwrap_or(Ty::Unknown), false, false, s.pos);
                }
                self.ctx.loop_depth += 1;
                self.stmts(body);
                self.ctx.loop_depth -= 1;
                self.scopes.pop();
            }
            StmtKind::Give(v) => {
                if !self.ctx.in_fn || self.ctx.in_closure || self.ctx.in_window {
                    self.err(Diag::new(s.pos, "`give` can only be used directly inside a function").hint(
                        if self.ctx.in_closure {
                            "You can't `give` from inside `attempt`; store the value in a `var` and give it after"
                        } else {
                            "To end the program early, use `exit(0)`"
                        },
                    ));
                    if let Some(e) = v {
                        self.expr(e, None);
                    }
                    return;
                }
                match (self.ctx.ret.clone(), v) {
                    (None, Some(e)) => {
                        self.expr(e, None);
                        self.err(Diag::new(s.pos, format!("{} doesn't say it gives back a value", self.ctx.fn_name))
                            .hint("Add the type after the inputs, like `to total(...) -> Number`, or write just `give` to stop early"));
                    }
                    (Some(t), None) => {
                        self.err(
                            Diag::new(s.pos, format!("{} must give back {}", self.ctx.fn_name, t.name()))
                                .hint("Write `give` followed by the value"),
                        );
                    }
                    (Some(t), Some(e)) => {
                        let vt = self.expr(e, Some(&t));
                        if !compatible(&t, &vt) {
                            self.mismatch(e.pos, &t, &vt, "The value given back");
                        }
                    }
                    (None, None) => {}
                }
            }
            StmtKind::Fail(e) => {
                self.expr(e, None);
                if !self.ctx.can_fail {
                    self.err(
                        Diag::new(
                            s.pos,
                            format!(
                                "`fail` can only be used in an action marked `can fail`, and {} isn't",
                                self.ctx.fn_name
                            ),
                        )
                        .hint("Add `, can fail` to the end of the function's header line"),
                    );
                }
            }
            StmtKind::Stop | StmtKind::Skip => {
                if self.ctx.loop_depth == 0 {
                    let w = if matches!(s.kind, StmtKind::Stop) { "stop" } else { "skip" };
                    self.err(Diag::new(s.pos, format!("`{w}` only works inside a loop")));
                }
            }
            StmtKind::Check { subject, arms, otherwise } => self.check_check(subject, arms, otherwise.as_deref()),
            StmtKind::Attempt { body, err_name, handler } => {
                let saved = self.ctx.clone();
                self.ctx.can_fail = true;
                self.ctx.in_closure = true;
                self.ctx.loop_depth = 0;
                self.stmts(body);
                self.ctx = saved;
                self.scopes.push(HashMap::new());
                self.declare(err_name, Ty::Text, false, false, s.pos);
                for h in handler {
                    self.stmt(h);
                }
                self.scopes.pop();
            }
            StmtKind::Expect(e) => {
                if !self.ctx.in_test {
                    self.err(Diag::new(s.pos, "`expect` only works inside a `test` block"));
                }
                self.cond(e, "expect");
            }
            StmtKind::Window { title, width, height, body } => {
                if self.ctx.in_fn || self.ctx.in_window || self.ctx.in_closure || self.ctx.in_test {
                    self.err(Diag::new(s.pos, "A window can only be opened from the main part of the program"));
                }
                self.info.features.insert("ui".into());
                self.expr(title, None);
                for d in [width, height] {
                    let t = self.expr(d, None);
                    if !t.is_numeric() {
                        self.err(Diag::new(d.pos, "A window's size must be numbers, like `size 400 by 300`"));
                    }
                }
                let saved = self.ctx.clone();
                self.ctx.in_window = true;
                self.ctx.can_fail = false;
                self.ctx.loop_depth = 0;
                self.ctx.fn_name = "the window".into();
                self.stmts(body);
                self.ctx = saved;
            }
            StmtKind::Ui(u) => self.ui(u),
        }
    }

    fn ui(&mut self, u: &Ui) {
        match u {
            Ui::Title(e) | Ui::Text(e) | Ui::Note(e) => {
                if self.expr(e, None) == Ty::Unit {
                    self.err(Diag::new(e.pos, "This doesn't give back a value to show"));
                }
            }
            Ui::Progress(e) => {
                let t = self.expr(e, Some(&Ty::Decimal));
                if !t.is_numeric() {
                    self.err(Diag::new(e.pos, "`progress` needs a number from 0.0 to 1.0"));
                }
            }
            Ui::Button { label, action } => {
                self.expr(label, None);
                if let Some(a) = action {
                    self.scopes.push(HashMap::new());
                    self.stmt(a);
                    self.scopes.pop();
                }
            }
            Ui::Input { target, hint } => {
                let t = self.expr(target, None);
                if !compatible(&Ty::Text, &t) {
                    self.mismatch(target.pos, &Ty::Text, &t, "An `input` box's variable");
                }
                self.require_place(target);
                if let Some(h) = hint {
                    self.expr(h, None);
                }
            }
            Ui::Slider { target, low, high } => {
                let t = self.expr(target, None);
                if !matches!(t, Ty::Number | Ty::Decimal) {
                    self.err(Diag::new(
                        target.pos,
                        format!("A slider needs a Number or Decimal variable, but this is {}", t.name()),
                    ));
                }
                self.require_place(target);
                for e in [low, high] {
                    let et = self.expr(e, Some(&t));
                    if !compatible(&t, &et) {
                        self.mismatch(e.pos, &t, &et, "The slider's limit");
                    }
                }
            }
            Ui::Checkbox { label, target } => {
                self.expr(label, None);
                let t = self.expr(target, None);
                if !compatible(&Ty::Bool, &t) {
                    self.mismatch(target.pos, &Ty::Bool, &t, "A checkbox's variable");
                }
                self.require_place(target);
            }
            Ui::Row(b) | Ui::Column(b) | Ui::Card(b) => self.stmts(b),
            Ui::Divider | Ui::Space => {}
        }
    }

    fn check_check(&mut self, subject: &Expr, arms: &[Arm], otherwise: Option<&[Stmt]>) {
        let st = self.expr(subject, None);
        for arm in arms {
            self.scopes.push(HashMap::new());
            let multi = arm.patterns.len() > 1;
            for pat in &arm.patterns {
                match pat {
                    Pattern::Value(e) => {
                        let t = self.expr(e, Some(&st));
                        if !compatible(&st, &t) {
                            self.mismatch(e.pos, &st, &t, "This `when` value");
                        }
                    }
                    Pattern::Range(e) => {
                        if !matches!(st, Ty::Number | Ty::Decimal | Ty::Unknown) {
                            self.err(Diag::new(
                                e.pos,
                                format!("A range only matches numbers, but this checks {}", st.name()),
                            ));
                        }
                        if let ExprKind::Range { start, end, .. } = &e.kind {
                            for x in [start, end] {
                                let t = self.expr(x, Some(&st));
                                if !compatible(&st, &t) {
                                    self.mismatch(x.pos, &st, &t, "The range's end");
                                }
                            }
                        }
                        self.info.types.insert(e.id, Ty::Range);
                    }
                    Pattern::Variant { name, binds, pos } => {
                        let Ty::Choice(c) = &st else {
                            if st != Ty::Unknown {
                                self.err(Diag::new(
                                    *pos,
                                    format!("`{name}` is an option of a choice, but this checks {}", st.name()),
                                ));
                            }
                            continue;
                        };
                        let info = self.info.choices[c].clone();
                        match info.variants.iter().find(|(v, _)| v == name) {
                            None => {
                                let names: Vec<&str> = info.variants.iter().map(|(v, _)| v.as_str()).collect();
                                self.err(
                                    Diag::new(*pos, format!("`{name}` isn't one of {c}'s options"))
                                        .hint(format!("The options are: {}", names.join(", "))),
                                );
                            }
                            Some((_, tys)) => {
                                if !binds.is_empty() && binds.len() != tys.len() {
                                    self.err(
                                        Diag::new(
                                            *pos,
                                            format!(
                                                "`{name}` holds {} value(s), but {} name(s) were given",
                                                tys.len(),
                                                binds.len()
                                            ),
                                        )
                                        .hint(format!("Name each value, or write just `when {name}` to ignore them")),
                                    );
                                }
                                if multi && !binds.is_empty() {
                                    self.err(Diag::new(
                                        *pos,
                                        "Names can't be used when one `when` has several options",
                                    ));
                                }
                                for (b, t) in binds.iter().zip(tys.iter()) {
                                    self.declare(b, t.clone(), false, false, *pos);
                                }
                            }
                        }
                    }
                    Pattern::Some(n) => match &st {
                        Ty::Maybe(t) => self.declare(n, (**t).clone(), false, false, subject.pos),
                        _ => {
                            self.err(Diag::new(subject.pos, "`when some(...)` only works when checking a Maybe value"))
                        }
                    },
                    Pattern::Nothing => {
                        if !matches!(st, Ty::Maybe(_) | Ty::Unknown) {
                            self.err(Diag::new(subject.pos, "`when nothing` only works when checking a Maybe value"));
                        }
                    }
                }
            }
            for s in &arm.body {
                self.stmt(s);
            }
            self.scopes.pop();
        }
        if let Some(o) = otherwise {
            self.stmts(o);
        }
        let pats: Vec<&Pattern> = arms.iter().flat_map(|a| a.patterns.iter()).collect();
        let full = match &st {
            Ty::Choice(c) => self.info.choices[c]
                .variants
                .iter()
                .all(|(v, _)| pats.iter().any(|p| matches!(p, Pattern::Variant { name, .. } if name == v))),
            Ty::Maybe(_) => {
                pats.iter().any(|p| matches!(p, Pattern::Some(_))) && pats.iter().any(|p| matches!(p, Pattern::Nothing))
            }
            _ => false,
        };
        if full {
            self.info.exhaustive.insert(subject.id);
        }
    }

    // --------------------------------------------------------------- expressions

    fn mark_decimal(&mut self, e: &Expr) {
        self.info.to_decimal.insert(e.id);
        self.info.types.insert(e.id, Ty::Decimal);
    }

    pub fn expr(&mut self, e: &Expr, expect: Option<&Ty>) -> Ty {
        let t = self.expr_inner(e, expect);
        let t = match expect {
            Some(Ty::Decimal) if t == Ty::Number => {
                self.info.to_decimal.insert(e.id);
                Ty::Decimal
            }
            Some(Ty::Maybe(inner)) if **inner == Ty::Decimal && t == Ty::Number => {
                self.info.to_decimal.insert(e.id);
                self.info.wrap_some.insert(e.id);
                Ty::Maybe(Box::new(Ty::Decimal))
            }
            Some(Ty::Maybe(inner))
                if !matches!(t, Ty::Maybe(_)) && t != Ty::Unit && !t.is_open() && compatible(inner, &t) =>
            {
                self.info.wrap_some.insert(e.id);
                Ty::Maybe(Box::new(t))
            }
            _ => t,
        };
        self.info.types.insert(e.id, t.clone());
        t
    }

    fn numeric_pair(&mut self, l: &Expr, lt: &Ty, r: &Expr, rt: &Ty) -> Option<Ty> {
        match (lt, rt) {
            (Ty::Number, Ty::Number) => Some(Ty::Number),
            (Ty::Decimal, Ty::Decimal) => Some(Ty::Decimal),
            (Ty::Number, Ty::Decimal) => {
                self.mark_decimal(l);
                Some(Ty::Decimal)
            }
            (Ty::Decimal, Ty::Number) => {
                self.mark_decimal(r);
                Some(Ty::Decimal)
            }
            (a, b) if (a.is_open() && b.is_numeric()) || (b.is_open() && a.is_numeric()) => Some(Ty::Unknown),
            _ => None,
        }
    }

    fn all_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.scopes.iter().flat_map(|s| s.keys().cloned()).collect();
        v.extend(self.info.fns.keys().cloned());
        v.extend(builtin_names().iter().map(|s| s.to_string()));
        v
    }

    fn expr_inner(&mut self, e: &Expr, expect: Option<&Ty>) -> Ty {
        match &e.kind {
            ExprKind::Number(_) => Ty::Number,
            ExprKind::Decimal(_) => Ty::Decimal,
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Text(parts) => {
                for p in parts {
                    if let TextPart::Code(x) = p
                        && self.expr(x, None) == Ty::Unit
                    {
                        self.err(Diag::new(x.pos, "This doesn't give back a value to put in the text"));
                    }
                }
                Ty::Text
            }
            ExprKind::Nothing => match expect {
                Some(Ty::Maybe(t)) => Ty::Maybe(t.clone()),
                _ => Ty::Maybe(Box::new(Ty::Unknown)),
            },
            ExprKind::Ident(n) => {
                if let Some(v) = self.lookup(n) {
                    return v.ty.clone();
                }
                if let Some(c) = self.info.variant_of.get(n).cloned() {
                    let nfields =
                        self.info.choices[&c].variants.iter().find(|(v, _)| v == n).map(|(_, t)| t.len()).unwrap_or(0);
                    if nfields > 0 {
                        self.err(Diag::new(
                            e.pos,
                            format!("`{n}` holds {nfields} value(s); give them in brackets, like `{n}(...)`"),
                        ));
                    }
                    self.info.calls.insert(e.id, CallKind::Variant { choice: c.clone() });
                    return Ty::Choice(c);
                }
                let d = if self.info.fns.contains_key(n) || builtin_names().contains(&n.as_str()) {
                    Diag::new(e.pos, format!("`{n}` is an action; call it with brackets, like `{n}()`"))
                } else if self.info.python_aliases.contains_key(n) {
                    Diag::new(
                        e.pos,
                        format!("`{n}` is a Python module; call one of its functions, like `{n}.something(...)`"),
                    )
                } else if self.info.things.contains_key(n) {
                    Diag::new(e.pos, format!("`{n}` is a kind of thing; make one with `{n}(field: value, ...)`"))
                } else {
                    let names = self.all_names();
                    let d = Diag::new(e.pos, format!("I don't know anything called `{n}`"));
                    match closest(n, names.iter().map(|s| s.as_str())) {
                        Some(s) => d.hint(format!("Did you mean `{s}`?")),
                        None => d.hint(format!("Create it first with `let {n} = ...` (or `var` if it will change)")),
                    }
                };
                self.err(d);
                Ty::Unknown
            }
            ExprKind::Me => match &self.ctx.method_of {
                Some(t) => Ty::Thing(t.clone()),
                None => {
                    self.err(Diag::new(e.pos, "`me` only works inside a thing's own actions"));
                    Ty::Unknown
                }
            },
            ExprKind::List(items) => {
                let want = match expect {
                    Some(Ty::List(t)) if **t != Ty::Unknown => Some((**t).clone()),
                    _ => None,
                };
                let tys: Vec<Ty> = items.iter().map(|it| self.expr(it, want.as_ref())).collect();
                let elem = self.unify_items(items, &tys, "list");
                Ty::List(Box::new(want.unwrap_or(elem)))
            }
            ExprKind::Map(entries) => {
                let (wk, wv) = match expect {
                    Some(Ty::Map(k, v)) => (Some((**k).clone()), Some((**v).clone())),
                    _ => (None, None),
                };
                let keys: Vec<&Expr> = entries.iter().map(|(k, _)| k).collect();
                let vals: Vec<&Expr> = entries.iter().map(|(_, v)| v).collect();
                let kt: Vec<Ty> = keys.iter().map(|k| self.expr(k, wk.as_ref())).collect();
                let vt: Vec<Ty> = vals.iter().map(|v| self.expr(v, wv.as_ref())).collect();
                let k = self.unify_items(&keys.iter().map(|x| (*x).clone()).collect::<Vec<_>>(), &kt, "map's keys");
                let v = self.unify_items(&vals.iter().map(|x| (*x).clone()).collect::<Vec<_>>(), &vt, "map's values");
                if !matches!(k, Ty::Number | Ty::Text | Ty::Bool | Ty::Unknown) {
                    self.err(Diag::new(e.pos, "Map keys must be Number, Text or Bool"));
                }
                Ty::Map(Box::new(wk.unwrap_or(k)), Box::new(wv.unwrap_or(v)))
            }
            ExprKind::Binary { op, left, right } => self.binary(e, *op, left, right),
            ExprKind::Unary { op, expr } => {
                let t = self.expr(expr, None);
                match op {
                    UnOp::Neg => {
                        if !t.is_numeric() {
                            self.err(Diag::new(e.pos, format!("`-` needs a number, but this is {}", t.name())));
                        }
                        t
                    }
                    UnOp::Not => {
                        if !compatible(&Ty::Bool, &t) {
                            self.err(Diag::new(e.pos, format!("`not` needs yes or no, but this is {}", t.name())));
                        }
                        Ty::Bool
                    }
                }
            }
            ExprKind::Range { start, end, .. } => {
                let a = self.expr(start, None);
                let b = self.expr(end, None);
                match self.numeric_pair(start, &a, end, &b) {
                    Some(Ty::Decimal) => {
                        self.decimal_ranges.insert(e.id);
                    }
                    Some(_) => {}
                    None => self.err(Diag::new(
                        e.pos,
                        format!("A range needs numbers on both sides, but got {} and {}", a.name(), b.name()),
                    )),
                }
                Ty::Range
            }
            ExprKind::Call { callee, args } => self.call(e, callee, args, expect),
            ExprKind::Member { recv, name, args } => self.member(e, recv, name, args.as_deref()),
            ExprKind::Index { recv, index } => {
                let rt = self.expr(recv, None);
                match &rt {
                    Ty::List(t) => {
                        let it = self.expr(index, Some(&Ty::Number));
                        if !compatible(&Ty::Number, &it) {
                            self.mismatch(index.pos, &Ty::Number, &it, "A list position");
                        }
                        (**t).clone()
                    }
                    Ty::Map(k, v) => {
                        let it = self.expr(index, Some(k));
                        if !compatible(k, &it) {
                            self.mismatch(index.pos, k, &it, "The key");
                        }
                        (**v).clone()
                    }
                    Ty::Text => {
                        self.expr(index, Some(&Ty::Number));
                        Ty::Text
                    }
                    t if t.is_open() => {
                        self.expr(index, None);
                        t.clone()
                    }
                    other => {
                        self.err(Diag::new(
                            e.pos,
                            format!("`[...]` works on lists, maps and text, but this is {}", other.name()),
                        ));
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Path(segs) => {
                let first = segs[0].clone();
                let known = first == "std"
                    || first == "core"
                    || self.info.rust_deps.iter().any(|(n, _)| n.replace('-', "_") == first);
                if !known {
                    self.err(
                        Diag::new(e.pos, format!("`{first}` isn't a Rust crate this file uses"))
                            .hint(format!("Add `use rust \"{first}\"` at the top of the file")),
                    );
                }
                Ty::Unknown
            }
            ExprKind::Lambda { .. } => {
                self.err(Diag::new(e.pos, "A `name -> value` shortcut only works inside list actions like map, keep, any, all, count and find"));
                Ty::Unknown
            }
            ExprKind::Button(label) => {
                if !self.ctx.in_window {
                    self.err(Diag::new(e.pos, "`button` only works inside a `window`"));
                }
                self.expr(label, None);
                Ty::Bool
            }
        }
    }

    fn unify_items(&mut self, items: &[Expr], tys: &[Ty], what: &str) -> Ty {
        let mut elem = Ty::Unknown;
        let any_dec = tys.contains(&Ty::Decimal);
        for (it, t) in items.iter().zip(tys.iter()) {
            if any_dec && *t == Ty::Number {
                self.mark_decimal(it);
                elem = Ty::Decimal;
                continue;
            }
            if elem == Ty::Unknown {
                elem = t.clone();
            } else if !compatible(&elem, t) {
                self.err(Diag::new(
                    it.pos,
                    format!(
                        "Every item in a {what} must be the same type: this is {}, but the first was {}",
                        t.name(),
                        elem.name()
                    ),
                ));
            } else {
                elem = merge(&elem, t);
            }
        }
        elem
    }

    fn binary(&mut self, e: &Expr, op: BinOp, l: &Expr, r: &Expr) -> Ty {
        match op {
            BinOp::And | BinOp::Or => {
                for x in [l, r] {
                    let t = self.expr(x, Some(&Ty::Bool));
                    if !compatible(&Ty::Bool, &t) {
                        self.err(Diag::new(
                            x.pos,
                            format!("`{}` joins yes/no values, but this is {}", op.word(), t.name()),
                        ));
                    }
                }
                Ty::Bool
            }
            BinOp::Add => {
                let lt = self.expr(l, None);
                let rt = self.expr(r, None);
                if let Some(t) = self.numeric_pair(l, &lt, r, &rt) {
                    return t;
                }
                match (&lt, &rt) {
                    (Ty::Text, o) | (o, Ty::Text) if *o != Ty::Unit => Ty::Text,
                    (Ty::List(a), Ty::List(b)) if compatible(a, b) => Ty::List(Box::new(merge(a, b))),
                    (a, b) if a.is_open() || b.is_open() => Ty::Unknown,
                    _ => {
                        self.err(Diag::new(e.pos, format!("I can't add {} and {}", lt.name(), rt.name())));
                        Ty::Unknown
                    }
                }
            }
            BinOp::Sub | BinOp::Mul | BinOp::Rem => {
                let lt = self.expr(l, None);
                let rt = self.expr(r, None);
                match self.numeric_pair(l, &lt, r, &rt) {
                    Some(t) => t,
                    None => {
                        let d = Diag::new(
                            e.pos,
                            format!("`{}` works on numbers, but these are {} and {}", op.word(), lt.name(), rt.name()),
                        );
                        self.err(if lt == Ty::Text { d.hint("To join text, use `+`") } else { d });
                        Ty::Unknown
                    }
                }
            }
            BinOp::Div => {
                let lt = self.expr(l, None);
                let rt = self.expr(r, None);
                match self.numeric_pair(l, &lt, r, &rt) {
                    Some(Ty::Number) => {
                        self.mark_decimal(l);
                        self.mark_decimal(r);
                        Ty::Decimal
                    }
                    Some(t) => t,
                    None => {
                        self.err(Diag::new(
                            e.pos,
                            format!("`/` works on numbers, but these are {} and {}", lt.name(), rt.name()),
                        ));
                        Ty::Unknown
                    }
                }
            }
            BinOp::Eq | BinOp::Ne => {
                let lt = self.expr(l, None);
                let rt = self.expr(r, Some(&lt));
                if lt == Ty::Number && rt == Ty::Decimal {
                    self.mark_decimal(l);
                } else if !compatible(&lt, &rt) && !compatible(&rt, &lt) {
                    self.err(Diag::new(
                        e.pos,
                        format!("I can't compare {} with {}; they are different types", lt.name(), rt.name()),
                    ));
                }
                Ty::Bool
            }
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                let lt = self.expr(l, None);
                let rt = self.expr(r, None);
                if self.numeric_pair(l, &lt, r, &rt).is_none() && !(lt == Ty::Text && rt == Ty::Text) {
                    self.err(Diag::new(
                        e.pos,
                        format!(
                            "`{}` compares numbers or text, but these are {} and {}",
                            op.word(),
                            lt.name(),
                            rt.name()
                        ),
                    ));
                }
                Ty::Bool
            }
        }
    }

    fn match_args(&mut self, args: &[Arg], params: &[(String, Ty)], what: &str, pos: Pos) -> Option<Vec<usize>> {
        if args.len() != params.len() {
            let names: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {}", t.name())).collect();
            self.err(Diag::new(pos, format!("`{what}` takes {} input(s), but got {}", params.len(), args.len())).hint(
                if names.is_empty() {
                    format!("Call it with empty brackets: `{what}()`")
                } else {
                    format!("It needs: {}", names.join(", "))
                },
            ));
            return None;
        }
        let named = args.iter().filter(|a| a.name.is_some()).count();
        if named == 0 {
            return Some((0..args.len()).collect());
        }
        if named != args.len() {
            self.err(Diag::new(pos, "Either name every input or none of them"));
            return None;
        }
        let mut order = Vec::new();
        for (pname, _) in params {
            match args.iter().position(|a| a.name.as_deref() == Some(pname.as_str())) {
                Some(i) => order.push(i),
                None => {
                    self.err(Diag::new(pos, format!("`{what}` is missing `{pname}`")));
                    return None;
                }
            }
        }
        for a in args {
            let n = a.name.as_deref().unwrap();
            if !params.iter().any(|(p, _)| p == n) {
                self.err(Diag::new(a.value.pos, format!("`{what}` has no input called `{n}`")));
                return None;
            }
        }
        Some(order)
    }

    fn typed_args(&mut self, args: &[Arg], params: &[(String, Ty)], what: &str, pos: Pos) -> Option<Vec<usize>> {
        let order = self.match_args(args, params, what, pos);
        match &order {
            Some(order) => {
                for (i, (pname, pty)) in params.iter().enumerate() {
                    let a = &args[order[i]].value;
                    let t = self.expr(a, Some(pty));
                    if !compatible(pty, &t) {
                        self.mismatch(a.pos, pty, &t, &format!("`{pname}`"));
                    }
                }
            }
            None => {
                for a in args {
                    self.expr(&a.value, None);
                }
            }
        }
        order
    }

    fn positional(params: &[Ty]) -> Vec<(String, Ty)> {
        params.iter().enumerate().map(|(i, t)| (format!("input {}", i + 1), t.clone())).collect()
    }

    fn call(&mut self, e: &Expr, callee: &Expr, args: &[Arg], expect: Option<&Ty>) -> Ty {
        match &callee.kind {
            ExprKind::Ident(n) => {
                if self.lookup(n).is_some() {
                    self.err(Diag::new(e.pos, format!("`{n}` is a value, not an action, so it can't be called")));
                    return Ty::Unknown;
                }
                if let Some(sig) = self.info.fns.get(n).cloned() {
                    let order = self.typed_args(args, &sig.params, n, e.pos).unwrap_or_default();
                    if sig.can_fail {
                        self.need_fail(e, &format!("`{n}`"));
                    }
                    self.info.calls.insert(e.id, CallKind::User { order });
                    return sig.ret;
                }
                if let Some(c) = self.info.variant_of.get(n).cloned() {
                    let tys = self.info.choices[&c]
                        .variants
                        .iter()
                        .find(|(v, _)| v == n)
                        .map(|(_, t)| t.clone())
                        .unwrap_or_default();
                    if args.iter().any(|a| a.name.is_some()) {
                        self.err(Diag::new(e.pos, format!("Give `{n}`'s values in order, without names")));
                    }
                    self.typed_args(
                        &args.iter().map(|a| Arg { name: None, value: a.value.clone() }).collect::<Vec<_>>(),
                        &Self::positional(&tys),
                        n,
                        e.pos,
                    );
                    self.info.calls.insert(e.id, CallKind::Variant { choice: c.clone() });
                    return Ty::Choice(c);
                }
                if let Some(t) = self.info.things.get(n).cloned() {
                    let order = self.typed_args(args, &t.fields, n, e.pos).unwrap_or_default();
                    self.info.calls.insert(e.id, CallKind::ThingNew { order });
                    return Ty::Thing(n.clone());
                }
                if let Some((module, sig)) = self.info.c_fns.get(n).cloned() {
                    self.typed_args(args, &sig.params, n, e.pos);
                    self.info.calls.insert(e.id, CallKind::C { module });
                    return sig.ret;
                }
                self.builtin_call(e, n, args, expect)
            }
            ExprKind::Path(_) => {
                self.expr(callee, None);
                for a in args {
                    self.expr(&a.value, None);
                }
                self.info.calls.insert(e.id, CallKind::Rust);
                Ty::Unknown
            }
            _ => {
                self.err(Diag::new(e.pos, "This can't be called like an action"));
                Ty::Unknown
            }
        }
    }

    fn builtin_call(&mut self, e: &Expr, n: &str, args: &[Arg], expect: Option<&Ty>) -> Ty {
        let pos = e.pos;
        let key: String;
        let ret = match n {
            "ask" => {
                if args.len() > 1 {
                    self.err(Diag::new(pos, "`ask` takes one input: the question to show"));
                }
                for a in args {
                    self.expr(&a.value, None);
                }
                key = "ask".into();
                Ty::Text
            }
            "to_text" => {
                self.typed_args(args, &Self::positional(&[Ty::Unknown]), n, pos);
                key = "to_text".into();
                Ty::Text
            }
            "some" => {
                let inner = match expect {
                    Some(Ty::Maybe(t)) => Some((**t).clone()),
                    _ => None,
                };
                let t = if args.len() == 1 {
                    self.expr(&args[0].value, inner.as_ref())
                } else {
                    self.err(Diag::new(pos, "`some` takes one value"));
                    Ty::Unknown
                };
                key = "some".into();
                Ty::Maybe(Box::new(t))
            }
            "min" | "max" | "abs" => {
                let want = if n == "abs" { 1 } else { 2 };
                if args.len() != want {
                    self.err(Diag::new(pos, format!("`{n}` takes {want} number(s)")));
                    for a in args {
                        self.expr(&a.value, None);
                    }
                    return Ty::Unknown;
                }
                let tys: Vec<Ty> = args.iter().map(|a| self.expr(&a.value, None)).collect();
                let t = if want == 1 {
                    tys[0].clone()
                } else {
                    self.numeric_pair(&args[0].value, &tys[0], &args[1].value, &tys[1]).unwrap_or(Ty::Unknown)
                };
                if !matches!(t, Ty::Number | Ty::Decimal) {
                    self.err(Diag::new(pos, format!("`{n}` works on numbers")));
                    return Ty::Unknown;
                }
                key = format!("{n}_{}", if t == Ty::Number { "number" } else { "decimal" });
                t
            }
            _ => match builtin_table(n) {
                Some(b) => {
                    if let Some(p) = b.perm
                        && !self.allows.contains(p)
                    {
                        self.err(Diag::new(pos, format!("`{n}` needs permission to use {p}"))
                                .hint(format!("Add `allow {p}` at the top of the file. Programs can't touch files, the network or other programs unless you say so")));
                    }
                    if let Some(f) = b.feature {
                        self.info.features.insert(f.into());
                    }
                    self.typed_args(args, &Self::positional(&b.params), n, pos);
                    if b.can_fail {
                        self.need_fail(e, &format!("`{n}`"));
                    }
                    key = n.into();
                    b.ret
                }
                None => {
                    let mut names: Vec<String> = self.info.fns.keys().cloned().collect();
                    names.extend(builtin_names().iter().map(|s| s.to_string()));
                    let d = Diag::new(pos, format!("I don't know an action called `{n}`"));
                    let d = match closest(n, names.iter().map(|s| s.as_str())) {
                        Some(s) => d.hint(format!("Did you mean `{s}`?")),
                        None => match n {
                            "print" | "println" | "echo" | "console" => {
                                d.hint("Use `show` to print, like `show \"Hello\"`")
                            }
                            "input" | "read" => d.hint("Use `ask(\"Your name?\")` to read what someone types"),
                            "len" | "length" | "size" => d.hint("Use `.length`, like `names.length`"),
                            _ => d.hint(format!("Make it with `to {n}(...)`")),
                        },
                    };
                    self.err(d);
                    for a in args {
                        self.expr(&a.value, None);
                    }
                    return Ty::Unknown;
                }
            },
        };
        self.info.calls.insert(e.id, CallKind::Builtin(key));
        ret
    }

    fn lambda(&mut self, args: Option<&[Arg]>, param_ty: &Ty, name: &str, pos: Pos) -> Ty {
        let Some([arg]) = args else {
            self.err(Diag::new(pos, format!("`{name}` takes one action, like `{name}(x -> x * 2)`")));
            return Ty::Unknown;
        };
        let ExprKind::Lambda { param, body } = &arg.value.kind else {
            self.expr(&arg.value, None);
            self.err(Diag::new(arg.value.pos, format!("`{name}` needs a shortcut action, like `{name}(x -> x * 2)`")));
            return Ty::Unknown;
        };
        self.scopes.push(HashMap::new());
        self.declare(param, param_ty.clone(), false, false, arg.value.pos);
        let saved = self.ctx.clone();
        self.ctx.can_fail = false;
        self.ctx.in_closure = true;
        let t = self.expr(body, None);
        self.ctx = saved;
        self.scopes.pop();
        self.info.types.insert(arg.value.id, Ty::Unknown);
        t
    }

    fn member(&mut self, e: &Expr, recv: &Expr, name: &str, args: Option<&[Arg]>) -> Ty {
        if let ExprKind::Ident(m) = &recv.kind
            && self.lookup(m).is_none()
            && let Some(module) = self.info.python_aliases.get(m).cloned()
        {
            let Some(args) = args else {
                self.err(Diag::new(e.pos, format!("Call it like `{m}.{name}(...)`")));
                return Ty::Dynamic;
            };
            for a in args {
                let t = self.expr(&a.value, None);
                if matches!(t, Ty::Thing(_) | Ty::Choice(_) | Ty::Unit | Ty::Range) {
                    self.err(Diag::new(
                        a.value.pos,
                        "Only numbers, text, yes/no, lists and maps can be sent to Python",
                    ));
                }
                if a.name.is_some() {
                    self.err(Diag::new(a.value.pos, "Python inputs are given in order, without names"));
                }
            }
            self.need_fail(e, "Calling Python");
            self.info.members.insert(e.id, MemberKind::Python { module });
            return Ty::Dynamic;
        }
        let rt = self.expr(recv, None);
        if name == "to_text" && args.is_none_or(|a| a.is_empty()) {
            self.info.members.insert(e.id, MemberKind::Builtin { key: "to_text".into(), mutates: false });
            return Ty::Text;
        }
        match &rt {
            Ty::Thing(t) => {
                let info = self.info.things[t].clone();
                if args.is_none()
                    && let Some((_, ft)) = info.fields.iter().find(|(f, _)| f == name)
                {
                    self.info.members.insert(e.id, MemberKind::Field);
                    return ft.clone();
                }
                if let Some(sig) = info.methods.get(name) {
                    let Some(args) = args else {
                        self.err(Diag::new(
                            e.pos,
                            format!("`{name}` is an action; call it with brackets: `.{name}()`"),
                        ));
                        return sig.ret.clone();
                    };
                    let order = self.typed_args(args, &sig.params, name, e.pos).unwrap_or_default();
                    let mutates = info.mutating.contains(name);
                    if mutates && place_root(recv).is_some() {
                        self.require_place(recv);
                    }
                    if sig.can_fail {
                        self.need_fail(e, &format!("`{name}`"));
                    }
                    self.info.members.insert(e.id, MemberKind::Method { mutates, order });
                    return sig.ret.clone();
                }
                let mut names: Vec<&str> = info.fields.iter().map(|(f, _)| f.as_str()).collect();
                names.extend(info.methods.keys().map(|s| s.as_str()));
                let d = Diag::new(e.pos, format!("{t} has no field or action called `{name}`"));
                let d = match closest(name, names.clone().into_iter()) {
                    Some(s) => d.hint(format!("Did you mean `{s}`?")),
                    None => d.hint(format!("{t} has: {}", names.join(", "))),
                };
                self.err(d);
                Ty::Unknown
            }
            Ty::Unknown => {
                if let Some(args) = args {
                    for a in args {
                        self.expr(&a.value, None);
                    }
                }
                self.info.members.insert(e.id, MemberKind::Raw);
                Ty::Unknown
            }
            _ => self.builtin_method(e, recv, &rt, name, args),
        }
    }

    fn builtin_method(&mut self, e: &Expr, recv: &Expr, rt: &Ty, name: &str, args: Option<&[Arg]>) -> Ty {
        use Ty::*;
        let pos = e.pos;
        let list = |t: Ty| List(Box::new(t));
        let maybe = |t: Ty| Maybe(Box::new(t));
        // (key, params, result, mutates, can_fail)
        let spec: Option<(&str, Vec<Ty>, Ty, bool, bool)> = match rt {
            Text => match name {
                "length" => Some(("text_length", vec![], Number, false, false)),
                "upper" => Some(("text_upper", vec![], Text, false, false)),
                "lower" => Some(("text_lower", vec![], Text, false, false)),
                "trim" => Some(("text_trim", vec![], Text, false, false)),
                "reversed" => Some(("text_reversed", vec![], Text, false, false)),
                "is_empty" => Some(("text_is_empty", vec![], Bool, false, false)),
                "contains" => Some(("text_contains", vec![Text], Bool, false, false)),
                "starts_with" => Some(("text_starts_with", vec![Text], Bool, false, false)),
                "ends_with" => Some(("text_ends_with", vec![Text], Bool, false, false)),
                "split" => Some(("text_split", vec![Text], list(Text), false, false)),
                "replace" => Some(("text_replace", vec![Text, Text], Text, false, false)),
                "to_number" => Some(("text_to_number", vec![], maybe(Number), false, false)),
                "to_decimal" => Some(("text_to_decimal", vec![], maybe(Decimal), false, false)),
                "characters" => Some(("text_characters", vec![], list(Text), false, false)),
                "lines" => Some(("text_lines", vec![], list(Text), false, false)),
                "words" => Some(("text_words", vec![], list(Text), false, false)),
                "repeat" => Some(("text_repeat", vec![Number], Text, false, false)),
                _ => None,
            },
            List(t) => {
                let t = (**t).clone();
                match name {
                    "length" => Some(("list_length", vec![], Number, false, false)),
                    "is_empty" => Some(("list_is_empty", vec![], Bool, false, false)),
                    "add" => Some(("list_add", vec![t.clone()], Unit, true, false)),
                    "remove" => Some(("list_remove", vec![Number], t.clone(), true, false)),
                    "insert" => Some(("list_insert", vec![Number, t.clone()], Unit, true, false)),
                    "clear" => Some(("list_clear", vec![], Unit, true, false)),
                    "sort" => Some(("list_sort", vec![], Unit, true, false)),
                    "first" => Some(("list_first", vec![], maybe(t.clone()), false, false)),
                    "last" => Some(("list_last", vec![], maybe(t.clone()), false, false)),
                    "contains" => Some(("list_contains", vec![t.clone()], Bool, false, false)),
                    "index_of" => Some(("list_index_of", vec![t.clone()], maybe(Number), false, false)),
                    "sum" => Some(("list_sum", vec![], t.clone(), false, false)),
                    "average" => Some(("list_average", vec![], Decimal, false, false)),
                    "max" => Some(("list_max", vec![], maybe(t.clone()), false, false)),
                    "min" => Some(("list_min", vec![], maybe(t.clone()), false, false)),
                    "sorted" => Some(("list_sorted", vec![], list(t.clone()), false, false)),
                    "reversed" => Some(("list_reversed", vec![], list(t.clone()), false, false)),
                    "join" => Some(("list_join", vec![Text], Text, false, false)),
                    "take" => Some(("list_take", vec![Number], list(t.clone()), false, false)),
                    "skip" => Some(("list_skip", vec![Number], list(t.clone()), false, false)),
                    "map" | "keep" | "any" | "all" | "count" | "find" => {
                        let bt = self.lambda(args, &t, name, pos);
                        let ret = match name {
                            "map" => list(bt),
                            "keep" => list(t.clone()),
                            "any" | "all" => Bool,
                            "count" => Number,
                            _ => maybe(t.clone()),
                        };
                        let key = format!("list_{name}");
                        self.info.members.insert(e.id, MemberKind::Builtin { key, mutates: false });
                        return ret;
                    }
                    _ => None,
                }
            }
            Map(k, v) => {
                let (k, v) = ((**k).clone(), (**v).clone());
                match name {
                    "length" => Some(("map_length", vec![], Number, false, false)),
                    "is_empty" => Some(("map_is_empty", vec![], Bool, false, false)),
                    "get" => Some(("map_get", vec![k], maybe(v), false, false)),
                    "set" => Some(("map_set", vec![k, v], Unit, true, false)),
                    "has" => Some(("map_has", vec![k], Bool, false, false)),
                    "remove" => Some(("map_remove", vec![k], Unit, true, false)),
                    "keys" => Some(("map_keys", vec![], list(k), false, false)),
                    "values" => Some(("map_values", vec![], list(v), false, false)),
                    _ => None,
                }
            }
            Number => match name {
                "to_decimal" => Some(("num_to_decimal", vec![], Decimal, false, false)),
                "abs" => Some(("num_abs", vec![], Number, false, false)),
                "pow" => Some(("num_pow", vec![Number], Number, false, false)),
                "is_even" => Some(("num_is_even", vec![], Bool, false, false)),
                "is_odd" => Some(("num_is_odd", vec![], Bool, false, false)),
                _ => None,
            },
            Decimal => match name {
                "round" => Some(("dec_round", vec![], Number, false, false)),
                "floor" => Some(("dec_floor", vec![], Number, false, false)),
                "ceil" => Some(("dec_ceil", vec![], Number, false, false)),
                "sqrt" => Some(("dec_sqrt", vec![], Decimal, false, false)),
                "abs" => Some(("dec_abs", vec![], Decimal, false, false)),
                "pow" => Some(("dec_pow", vec![Decimal], Decimal, false, false)),
                "round_to" => Some(("dec_round_to", vec![Number], Decimal, false, false)),
                _ => None,
            },
            Maybe(t) => match name {
                "or" => Some(("maybe_or", vec![(**t).clone()], (**t).clone(), false, false)),
                "is_something" => Some(("maybe_is_something", vec![], Bool, false, false)),
                "is_nothing" => Some(("maybe_is_nothing", vec![], Bool, false, false)),
                _ => None,
            },
            Dynamic => match name {
                "to_number" => Some(("dyn_to_number", vec![], Number, false, true)),
                "to_decimal" => Some(("dyn_to_decimal", vec![], Decimal, false, true)),
                "to_list" => Some(("dyn_to_list", vec![], list(Dynamic), false, true)),
                "get" => Some(("dyn_get", vec![Text], Dynamic, false, true)),
                _ => None,
            },
            _ => None,
        };
        let Some((key, params, ret, mutates, can_fail)) = spec else {
            let names = method_names(rt);
            let d = Diag::new(pos, format!("{} has no action called `{name}`", rt.name()));
            let d = match closest(name, names.iter().copied()) {
                Some(s) => d.hint(format!("Did you mean `{s}`?")),
                None => d.hint(format!("{} has: {}", rt.name(), names.join(", "))),
            };
            self.err(d);
            if let Some(args) = args {
                for a in args {
                    self.expr(&a.value, None);
                }
            }
            return Unknown;
        };
        let given = args.unwrap_or(&[]);
        self.typed_args(given, &Self::positional(&params), name, pos);
        if matches!(key, "list_sort" | "list_sorted" | "list_max" | "list_min")
            && let List(t) = rt
            && !matches!(**t, Number | Decimal | Text | Bool | Unknown)
        {
            self.err(Diag::new(pos, format!("`{name}` needs a list of numbers or text, but this is {}", rt.name())));
        }
        if matches!(key, "list_sum" | "list_average")
            && let List(t) = rt
            && !matches!(**t, Number | Decimal | Unknown)
        {
            self.err(Diag::new(pos, format!("`{name}` needs a list of numbers, but this is {}", rt.name())));
        }
        if mutates {
            if place_root(recv).is_some() {
                self.require_place(recv);
            }
            if key == "list_add"
                && let Some(a) = given.first()
            {
                let at = self.info.ty(&a.value);
                self.refine(recv, &List(Box::new(at)));
            }
            if key == "map_set" && given.len() == 2 {
                let kt = self.info.ty(&given[0].value);
                let vt = self.info.ty(&given[1].value);
                self.refine(recv, &Map(Box::new(kt), Box::new(vt)));
            }
        }
        if can_fail {
            self.need_fail(e, &format!("`.{name}`"));
        }
        self.info.members.insert(e.id, MemberKind::Builtin { key: key.to_string(), mutates });
        ret
    }
}

fn body_mutates(body: &[Stmt], mutating: &HashSet<String>) -> bool {
    let mut found = false;
    walk_stmts(body, &mut |s| {
        if let StmtKind::Set { target, .. } = &s.kind
            && matches!(place_root(target).map(|r| &r.kind), Some(ExprKind::Me))
        {
            found = true;
        }
        if let StmtKind::Ui(Ui::Input { target, .. } | Ui::Slider { target, .. } | Ui::Checkbox { target, .. }) =
            &s.kind
            && matches!(place_root(target).map(|r| &r.kind), Some(ExprKind::Me))
        {
            found = true;
        }
        for e in stmt_exprs(s) {
            e.walk(&mut |x| {
                if let ExprKind::Member { recv, name, args: Some(_) } = &x.kind {
                    let rooted = matches!(place_root(recv).map(|r| &r.kind), Some(ExprKind::Me));
                    let direct_me = matches!(recv.kind, ExprKind::Me);
                    if rooted && ((!direct_me && MUT_BUILTINS.contains(&name.as_str())) || mutating.contains(name)) {
                        found = true;
                    }
                }
            });
        }
    });
    found
}
