//! The shape of an NHSP program after parsing.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
    /// Which source file (0 is the main file; `use file` adds more).
    pub file: u16,
}

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub items: Vec<Item>,
    pub main: Vec<Stmt>,
    pub allows: Vec<(String, Pos)>,
    pub uses: Vec<Use>,
}

#[derive(Debug, Clone)]
pub enum Use {
    Rust { name: String, version: String, pos: Pos },
    Python { module: String, alias: String, pos: Pos },
    C { lib: String, funcs: Vec<Func>, pos: Pos },
    File { path: String, pos: Pos },
}

#[derive(Debug, Clone)]
pub enum Item {
    Func(Func),
    Thing(Thing),
    Choice(Choice),
    Test(Test),
}

#[derive(Debug, Clone)]
pub struct Func {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub can_fail: bool,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: TypeExpr,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Thing {
    pub name: String,
    pub fields: Vec<(String, TypeExpr, Pos)>,
    pub methods: Vec<Func>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub name: String,
    pub variants: Vec<Variant>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<(String, TypeExpr)>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Test {
    pub name: String,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub enum TypeExpr {
    Named(String, Pos),
    List(Box<TypeExpr>),
    Map(Box<TypeExpr>, Box<TypeExpr>),
    Maybe(Box<TypeExpr>),
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let { name: String, mutable: bool, ty: Option<TypeExpr>, value: Expr },
    Set { target: Expr, value: Expr },
    Call(Expr),
    Show(Vec<Expr>),
    If { cond: Expr, then: Vec<Stmt>, elifs: Vec<(Expr, Vec<Stmt>)>, els: Option<Vec<Stmt>> },
    While { cond: Expr, body: Vec<Stmt> },
    Repeat { count: Option<Expr>, body: Vec<Stmt> },
    ForEach { var: String, var2: Option<String>, iter: Expr, body: Vec<Stmt> },
    Give(Option<Expr>),
    Fail(Expr),
    Stop,
    Skip,
    Check { subject: Expr, arms: Vec<Arm>, otherwise: Option<Vec<Stmt>> },
    Attempt { body: Vec<Stmt>, err_name: String, handler: Vec<Stmt> },
    Expect(Expr),
    Window { title: Expr, width: Expr, height: Expr, body: Vec<Stmt> },
    Ui(Ui),
}

#[derive(Debug, Clone)]
pub enum Ui {
    Title(Expr),
    Text(Expr),
    Note(Expr),
    Button { label: Expr, action: Option<Box<Stmt>> },
    Input { target: Expr, hint: Option<Expr> },
    Slider { target: Expr, low: Expr, high: Expr },
    Checkbox { label: Expr, target: Expr },
    Progress(Expr),
    Row(Vec<Stmt>),
    Column(Vec<Stmt>),
    Card(Vec<Stmt>),
    Divider,
    Space,
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub patterns: Vec<Pattern>,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Value(Expr),
    Range(Expr),
    Variant { name: String, binds: Vec<String>, pos: Pos },
    Some(String),
    Nothing,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub id: u32,
    pub kind: ExprKind,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub enum TextPart {
    Lit(String),
    Code(Expr),
}

#[derive(Debug, Clone)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn word(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "is",
            BinOp::Ne => "is not",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
            BinOp::And => "and",
            BinOp::Or => "or",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Number(i64),
    Decimal(f64),
    Text(Vec<TextPart>),
    Bool(bool),
    Nothing,
    Ident(String),
    Me,
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Unary { op: UnOp, expr: Box<Expr> },
    Range { start: Box<Expr>, end: Box<Expr>, inclusive: bool },
    Call { callee: Box<Expr>, args: Vec<Arg> },
    Member { recv: Box<Expr>, name: String, args: Option<Vec<Arg>> },
    Index { recv: Box<Expr>, index: Box<Expr> },
    Path(Vec<String>),
    Lambda { param: String, body: Box<Expr> },
    Button(Box<Expr>),
}

impl Expr {
    /// Visit this expression and every expression inside it.
    pub fn walk(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        match &self.kind {
            ExprKind::Text(parts) => {
                for p in parts {
                    if let TextPart::Code(e) = p {
                        e.walk(f);
                    }
                }
            }
            ExprKind::List(xs) => xs.iter().for_each(|x| x.walk(f)),
            ExprKind::Map(kv) => kv.iter().for_each(|(k, v)| {
                k.walk(f);
                v.walk(f)
            }),
            ExprKind::Binary { left, right, .. } => {
                left.walk(f);
                right.walk(f)
            }
            ExprKind::Unary { expr, .. } => expr.walk(f),
            ExprKind::Range { start, end, .. } => {
                start.walk(f);
                end.walk(f)
            }
            ExprKind::Call { callee, args } => {
                callee.walk(f);
                args.iter().for_each(|a| a.value.walk(f))
            }
            ExprKind::Member { recv, args, .. } => {
                recv.walk(f);
                if let Some(args) = args {
                    args.iter().for_each(|a| a.value.walk(f))
                }
            }
            ExprKind::Index { recv, index } => {
                recv.walk(f);
                index.walk(f)
            }
            ExprKind::Lambda { body, .. } => body.walk(f),
            ExprKind::Button(e) => e.walk(f),
            _ => {}
        }
    }
}

/// Visit every statement (including nested blocks) in a list.
pub fn walk_stmts(stmts: &[Stmt], f: &mut dyn FnMut(&Stmt)) {
    for s in stmts {
        f(s);
        match &s.kind {
            StmtKind::If { then, elifs, els, .. } => {
                walk_stmts(then, f);
                for (_, b) in elifs {
                    walk_stmts(b, f);
                }
                if let Some(b) = els {
                    walk_stmts(b, f);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::Repeat { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::Window { body, .. } => walk_stmts(body, f),
            StmtKind::Check { arms, otherwise, .. } => {
                for a in arms {
                    walk_stmts(&a.body, f);
                }
                if let Some(b) = otherwise {
                    walk_stmts(b, f);
                }
            }
            StmtKind::Attempt { body, handler, .. } => {
                walk_stmts(body, f);
                walk_stmts(handler, f);
            }
            StmtKind::Ui(Ui::Row(b)) | StmtKind::Ui(Ui::Column(b)) | StmtKind::Ui(Ui::Card(b)) => walk_stmts(b, f),
            StmtKind::Ui(Ui::Button { action: Some(a), .. }) => walk_stmts(std::slice::from_ref(a), f),
            _ => {}
        }
    }
}

/// The expressions that sit directly in a statement (not in nested blocks).
pub fn stmt_exprs(s: &Stmt) -> Vec<&Expr> {
    match &s.kind {
        StmtKind::Let { value, .. } => vec![value],
        StmtKind::Set { target, value } => vec![target, value],
        StmtKind::Call(e) | StmtKind::Fail(e) | StmtKind::Expect(e) => vec![e],
        StmtKind::Show(es) => es.iter().collect(),
        StmtKind::If { cond, elifs, .. } => {
            let mut v = vec![cond];
            v.extend(elifs.iter().map(|(c, _)| c));
            v
        }
        StmtKind::While { cond, .. } => vec![cond],
        StmtKind::Repeat { count, .. } => count.iter().collect(),
        StmtKind::ForEach { iter, .. } => vec![iter],
        StmtKind::Give(e) => e.iter().collect(),
        StmtKind::Check { subject, .. } => vec![subject],
        StmtKind::Window { title, width, height, .. } => vec![title, width, height],
        StmtKind::Ui(u) => match u {
            Ui::Title(e) | Ui::Text(e) | Ui::Note(e) | Ui::Progress(e) => vec![e],
            Ui::Button { label, .. } => vec![label],
            Ui::Input { target, hint } => {
                let mut v = vec![target];
                v.extend(hint.iter());
                v
            }
            Ui::Slider { target, low, high } => vec![target, low, high],
            Ui::Checkbox { label, target } => vec![label, target],
            _ => vec![],
        },
        _ => vec![],
    }
}
