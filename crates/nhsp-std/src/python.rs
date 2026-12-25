//! A simple bridge to Python: each call runs `python3` and passes JSON.
//! It's slower than calling Rust, but needs nothing extra installed.

use crate::Show;
use std::collections::BTreeMap;
use std::io::Write;

pub type Dynamic = serde_json::Value;

pub trait ToDynamic {
    fn to_dynamic(&self) -> Dynamic;
}
impl ToDynamic for i64 {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::from(*self)
    }
}
impl ToDynamic for f64 {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::from(*self)
    }
}
impl ToDynamic for bool {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::from(*self)
    }
}
impl ToDynamic for String {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::from(self.clone())
    }
}
impl ToDynamic for Dynamic {
    fn to_dynamic(&self) -> Dynamic {
        self.clone()
    }
}
impl<T: ToDynamic> ToDynamic for Vec<T> {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::Array(self.iter().map(|x| x.to_dynamic()).collect())
    }
}
impl<T: ToDynamic> ToDynamic for Option<T> {
    fn to_dynamic(&self) -> Dynamic {
        match self {
            Some(x) => x.to_dynamic(),
            None => Dynamic::Null,
        }
    }
}
impl<K: Show, V: ToDynamic> ToDynamic for BTreeMap<K, V> {
    fn to_dynamic(&self) -> Dynamic {
        Dynamic::Object(self.iter().map(|(k, v)| (k.show(), v.to_dynamic())).collect())
    }
}

pub fn to_dynamic<T: ToDynamic + ?Sized>(v: &T) -> Dynamic {
    v.to_dynamic()
}

impl Show for Dynamic {
    fn show(&self) -> String {
        match self {
            Dynamic::Null => "nothing".into(),
            Dynamic::Bool(b) => b.show(),
            Dynamic::Number(n) => n.to_string(),
            Dynamic::String(s) => s.clone(),
            Dynamic::Array(a) => a.show(),
            Dynamic::Object(o) => {
                let items: Vec<String> = o.iter().map(|(k, v)| format!("{k:?}: {}", v.show_inner())).collect();
                format!("{{{}}}", items.join(", "))
            }
        }
    }
    fn show_inner(&self) -> String {
        match self {
            Dynamic::String(s) => format!("{s:?}"),
            other => other.show(),
        }
    }
}

const SCRIPT: &str = r#"
import json, sys, importlib
req = json.load(sys.stdin)
obj = importlib.import_module(req["module"])
for part in req["func"].split("."):
    obj = getattr(obj, part)
res = obj(*req["args"])
def conv(x):
    if x is None or isinstance(x, (bool, int, float, str)):
        return x
    if isinstance(x, dict):
        return {str(k): conv(v) for k, v in x.items()}
    try:
        return [conv(i) for i in x]
    except TypeError:
        return str(x)
sys.stdout.write(json.dumps(conv(res)))
"#;

pub fn python_call(module: &str, func: &str, args: Vec<Dynamic>) -> Result<Dynamic, String> {
    let req = serde_json::json!({ "module": module, "func": func, "args": args }).to_string();
    let mut last_err = String::new();
    for exe in ["python3", "python"] {
        let child = std::process::Command::new(exe)
            .args(["-I", "-c", SCRIPT])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(req.as_bytes());
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err.lines().last().unwrap_or("unknown error").to_string();
            return Err(format!("Python's {module}.{func} failed: {last}"));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        return serde_json::from_str(&text).map_err(|e| format!("Python gave back something unreadable: {e}"));
    }
    Err(format!("Python isn't installed (looked for python3 and python): {last_err}"))
}

pub fn dyn_to_number(v: &Dynamic) -> Result<i64, String> {
    match v {
        Dynamic::Number(n) => {
            n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).ok_or_else(|| "number too big".into())
        }
        Dynamic::String(s) => s.trim().parse().map_err(|_| format!("{s:?} is not a whole number")),
        other => Err(format!("{} is not a number", other.show_inner())),
    }
}
pub fn dyn_to_decimal(v: &Dynamic) -> Result<f64, String> {
    match v {
        Dynamic::Number(n) => n.as_f64().ok_or_else(|| "bad number".into()),
        Dynamic::String(s) => s.trim().parse().map_err(|_| format!("{s:?} is not a number")),
        other => Err(format!("{} is not a number", other.show_inner())),
    }
}
pub fn dyn_to_list(v: &Dynamic) -> Result<Vec<Dynamic>, String> {
    match v {
        Dynamic::Array(a) => Ok(a.clone()),
        other => Err(format!("{} is not a list", other.show_inner())),
    }
}
pub fn dyn_get(v: &Dynamic, key: String) -> Result<Dynamic, String> {
    match v {
        Dynamic::Object(o) => o.get(&key).cloned().ok_or_else(|| format!("there is no {key:?} in {}", v.show_inner())),
        other => Err(format!("{} has no fields", other.show_inner())),
    }
}
