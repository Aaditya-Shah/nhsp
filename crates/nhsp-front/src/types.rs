//! The types NHSP knows about.

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Number,
    Decimal,
    Text,
    Bool,
    Unit,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Maybe(Box<Ty>),
    Thing(String),
    Choice(String),
    Range,
    /// A value that came from Python.
    Dynamic,
    /// A value from Rust code that NHSP doesn't track (Rust's own checks still apply).
    Unknown,
}

impl Ty {
    pub fn name(&self) -> String {
        match self {
            Ty::Number => "Number".into(),
            Ty::Decimal => "Decimal".into(),
            Ty::Text => "Text".into(),
            Ty::Bool => "Bool".into(),
            Ty::Unit => "nothing (no value)".into(),
            Ty::List(t) => format!("List of {}", t.name()),
            Ty::Map(k, v) => format!("Map of {} to {}", k.name(), v.name()),
            Ty::Maybe(t) => format!("Maybe {}", t.name()),
            Ty::Thing(n) | Ty::Choice(n) => n.clone(),
            Ty::Range => "a range".into(),
            Ty::Dynamic => "a Python value".into(),
            Ty::Unknown => "an outside value".into(),
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::Number | Ty::Decimal | Ty::Unknown | Ty::Dynamic)
    }

    /// Cheap to copy, so no `.clone()` is needed in the generated Rust.
    pub fn is_copy(&self) -> bool {
        matches!(self, Ty::Number | Ty::Decimal | Ty::Bool | Ty::Unit)
    }

    pub fn is_open(&self) -> bool {
        matches!(self, Ty::Unknown | Ty::Dynamic)
    }

    /// Does any part of this type still need to be worked out?
    pub fn has_unknown(&self) -> bool {
        match self {
            Ty::Unknown => true,
            Ty::List(t) | Ty::Maybe(t) => t.has_unknown(),
            Ty::Map(k, v) => k.has_unknown() || v.has_unknown(),
            _ => false,
        }
    }

    /// The Rust spelling of this type.
    pub fn rust(&self) -> String {
        match self {
            Ty::Number => "i64".into(),
            Ty::Decimal => "f64".into(),
            Ty::Text => "String".into(),
            Ty::Bool => "bool".into(),
            Ty::Unit => "()".into(),
            Ty::List(t) => format!("Vec<{}>", t.rust()),
            Ty::Map(k, v) => format!("std::collections::BTreeMap<{}, {}>", k.rust(), v.rust()),
            Ty::Maybe(t) => format!("Option<{}>", t.rust()),
            Ty::Thing(n) | Ty::Choice(n) => n.clone(),
            Ty::Range => "_".into(),
            Ty::Dynamic => "nhsp_std::Dynamic".into(),
            Ty::Unknown => "_".into(),
        }
    }
}

/// Can a value of type `actual` be used where `expected` is wanted (without conversion)?
pub fn compatible(expected: &Ty, actual: &Ty) -> bool {
    if expected.is_open() || actual.is_open() {
        return true;
    }
    match (expected, actual) {
        (Ty::List(a), Ty::List(b)) | (Ty::Maybe(a), Ty::Maybe(b)) => compatible(a, b),
        (Ty::Map(a, b), Ty::Map(c, d)) => compatible(a, c) && compatible(b, d),
        _ => expected == actual,
    }
}

/// Combine what we know from two types (used to fill in `[]` or `nothing`).
pub fn merge(a: &Ty, b: &Ty) -> Ty {
    match (a, b) {
        (Ty::Unknown, x) | (x, Ty::Unknown) => x.clone(),
        (Ty::List(x), Ty::List(y)) => Ty::List(Box::new(merge(x, y))),
        (Ty::Maybe(x), Ty::Maybe(y)) => Ty::Maybe(Box::new(merge(x, y))),
        (Ty::Map(k1, v1), Ty::Map(k2, v2)) => Ty::Map(Box::new(merge(k1, k2)), Box::new(merge(v1, v2))),
        _ => a.clone(),
    }
}
