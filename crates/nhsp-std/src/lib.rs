//! Runtime library for programs written in Nex Hunter Sky Portal (NHSP).
//!
//! Generated Rust calls these helpers. Everything here is safe Rust
//! (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
// Generated code passes `&Vec` and `&String`, so these helpers take them as-is.
#![allow(clippy::ptr_arg)]

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::Write;

#[cfg(feature = "ui")]
pub mod ui;

// ------------------------------------------------------------------ showing

/// How a value is turned into text for `show` and `"{...}"`.
pub trait Show {
    fn show(&self) -> String;
    /// How the value looks inside a list or a thing (text gets quotes).
    fn show_inner(&self) -> String {
        self.show()
    }
}

impl Show for String {
    fn show(&self) -> String {
        self.clone()
    }
    fn show_inner(&self) -> String {
        format!("{self:?}")
    }
}
impl Show for str {
    fn show(&self) -> String {
        self.to_string()
    }
    fn show_inner(&self) -> String {
        format!("{self:?}")
    }
}
impl Show for i64 {
    fn show(&self) -> String {
        self.to_string()
    }
}
impl Show for f64 {
    fn show(&self) -> String {
        self.to_string()
    }
}
impl Show for bool {
    fn show(&self) -> String {
        if *self { "yes".into() } else { "no".into() }
    }
}
impl Show for () {
    fn show(&self) -> String {
        "nothing".into()
    }
}
impl<T: Show> Show for Vec<T> {
    fn show(&self) -> String {
        let items: Vec<String> = self.iter().map(|x| x.show_inner()).collect();
        format!("[{}]", items.join(", "))
    }
}
impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        match self {
            Some(x) => x.show(),
            None => "nothing".into(),
        }
    }
    fn show_inner(&self) -> String {
        match self {
            Some(x) => x.show_inner(),
            None => "nothing".into(),
        }
    }
}
impl<K: Show, V: Show> Show for BTreeMap<K, V> {
    fn show(&self) -> String {
        let items: Vec<String> = self.iter().map(|(k, v)| format!("{}: {}", k.show_inner(), v.show_inner())).collect();
        format!("{{{}}}", items.join(", "))
    }
}
impl<T: Show + ?Sized> Show for &T {
    fn show(&self) -> String {
        (**self).show()
    }
    fn show_inner(&self) -> String {
        (**self).show_inner()
    }
}

#[doc(hidden)]
pub struct Wrap<'a, T: ?Sized>(pub &'a T);
#[doc(hidden)]
pub trait ViaShow {
    fn nhsp_text(&self) -> String;
}
impl<T: Show + ?Sized> ViaShow for &&Wrap<'_, T> {
    fn nhsp_text(&self) -> String {
        self.0.show()
    }
}
#[doc(hidden)]
pub trait ViaDisplay {
    fn nhsp_text(&self) -> String;
}
impl<T: std::fmt::Display + ?Sized> ViaDisplay for &Wrap<'_, T> {
    fn nhsp_text(&self) -> String {
        format!("{}", self.0)
    }
}
#[doc(hidden)]
pub trait ViaDebug {
    fn nhsp_text(&self) -> String;
}
impl<T: std::fmt::Debug + ?Sized> ViaDebug for Wrap<'_, T> {
    fn nhsp_text(&self) -> String {
        format!("{:?}", self.0)
    }
}

/// Turn any value into text: NHSP values first, then anything Rust can print.
#[macro_export]
macro_rules! nhsp_text {
    ($e:expr) => {{
        #[allow(unused_imports)]
        use $crate::{ViaDebug, ViaDisplay, ViaShow};
        (&&&$crate::Wrap(&$e)).nhsp_text()
    }};
}

// ------------------------------------------------------------------ running

fn friendly(msg: &str) -> String {
    if msg.contains("overflow") {
        "A number got too big or too small to hold (whole numbers go from -9223372036854775808 to 9223372036854775807)"
            .into()
    } else if msg.contains("divide by zero") || msg.contains("remainder with a divisor of zero") {
        "Can't divide a whole number by zero".into()
    } else {
        msg.to_string()
    }
}

fn install_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "something went wrong".into()
        };
        eprintln!("\nProblem: {}", friendly(&msg));
    }));
}

/// Runs the main part of a program and reports a failure in plain words.
pub fn run(f: impl FnOnce() -> Result<(), String>) {
    install_hook();
    let result = f();
    let _ = std::io::stdout().flush();
    if let Err(e) = result {
        eprintln!("Problem: {e}");
        std::process::exit(1);
    }
}

pub fn run_test(name: &str, f: impl FnOnce() -> Result<(), String>) {
    if let Err(e) = f() {
        panic!("test \"{name}\" failed: {e}");
    }
}

pub fn expect_true(ok: bool, line: u32) -> Result<(), String> {
    if ok { Ok(()) } else { Err(format!("the `expect` on line {line} was not true")) }
}

pub fn expect_equal(ok: bool, left: String, right: String, line: u32) -> Result<(), String> {
    if ok { Ok(()) } else { Err(format!("on line {line}, expected {left} to be {right}")) }
}

// ----------------------------------------------------------------- built-ins

pub fn ask(prompt: String) -> String {
    if !prompt.is_empty() {
        print!("{prompt} ");
        let _ = std::io::stdout().flush();
    }
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => {
            // Nothing more to read (for example the input was a file that ended).
            let _ = std::io::stdout().flush();
            std::process::exit(0);
        }
        Ok(_) => {}
    }
    line.trim_end_matches(['\n', '\r']).to_string()
}

thread_local! {
    static SEED: Cell<u64> = Cell::new({
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        (t ^ 0x9E37_79B9_7F4A_7C15) | 1
    });
}

fn next_u64() -> u64 {
    SEED.with(|s| {
        let mut x = s.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        s.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    })
}

/// A random whole number from `low` to `high`, both included.
pub fn random(low: i64, high: i64) -> i64 {
    let (lo, hi) = if low <= high { (low, high) } else { (high, low) };
    let span = (hi as i128 - lo as i128 + 1) as u128;
    (lo as i128 + (next_u64() as u128 % span) as i128) as i64
}

pub fn random_decimal() -> f64 {
    (next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

pub fn wait(seconds: f64) {
    if seconds > 0.0 {
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    }
}

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Today's date (UTC) as YYYY-MM-DD.
pub fn today() -> String {
    let days = (now() / 86_400.0).floor() as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}

fn io_err(what: &str, path: &str, e: std::io::Error) -> String {
    let why = match e.kind() {
        std::io::ErrorKind::NotFound => "it doesn't exist".to_string(),
        std::io::ErrorKind::PermissionDenied => "permission was denied".to_string(),
        _ => e.to_string(),
    };
    format!("couldn't {what} \"{path}\" because {why}")
}

pub fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| io_err("read", &path, e))
}
pub fn write_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| io_err("write", &path, e))
}
pub fn append_file(path: String, text: String) -> Result<(), String> {
    let mut f =
        std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| io_err("open", &path, e))?;
    f.write_all(text.as_bytes()).map_err(|e| io_err("write", &path, e))
}
pub fn file_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}
pub fn list_files(dir: String) -> Result<Vec<String>, String> {
    let mut v = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| io_err("list", &dir, e))? {
        let entry = entry.map_err(|e| io_err("list", &dir, e))?;
        v.push(entry.file_name().to_string_lossy().to_string());
    }
    v.sort();
    Ok(v)
}
pub fn delete_file(path: String) -> Result<(), String> {
    std::fs::remove_file(&path).map_err(|e| io_err("delete", &path, e))
}

#[cfg(feature = "net")]
pub fn fetch(url: String) -> Result<String, String> {
    let mut resp = ureq::get(&url).call().map_err(|e| format!("couldn't fetch {url}: {e}"))?;
    resp.body_mut().read_to_string().map_err(|e| format!("couldn't read the answer from {url}: {e}"))
}

pub fn run_command(command: String) -> Result<String, String> {
    let out = if cfg!(windows) {
        std::process::Command::new("cmd").args(["/C", &command]).output()
    } else {
        std::process::Command::new("sh").args(["-c", &command]).output()
    }
    .map_err(|e| format!("couldn't run `{command}`: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        Err(format!("`{command}` failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

pub fn env(name: String) -> Option<String> {
    std::env::var(name).ok()
}
pub fn arguments() -> Vec<String> {
    std::env::args().skip(1).collect()
}
pub fn exit(code: i64) {
    let _ = std::io::stdout().flush();
    std::process::exit(code as i32);
}
pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
pub fn round(x: f64) -> i64 {
    x.round() as i64
}
pub fn pi() -> f64 {
    std::f64::consts::PI
}
pub fn min_number(a: i64, b: i64) -> i64 {
    a.min(b)
}
pub fn max_number(a: i64, b: i64) -> i64 {
    a.max(b)
}
pub fn min_decimal(a: f64, b: f64) -> f64 {
    a.min(b)
}
pub fn max_decimal(a: f64, b: f64) -> f64 {
    a.max(b)
}
pub fn abs_number(a: i64) -> i64 {
    a.abs()
}
pub fn abs_decimal(a: f64) -> f64 {
    a.abs()
}

// --------------------------------------------------------------------- text

pub fn text_length(s: &String) -> i64 {
    s.chars().count() as i64
}
pub fn text_upper(s: &String) -> String {
    s.to_uppercase()
}
pub fn text_lower(s: &String) -> String {
    s.to_lowercase()
}
pub fn text_trim(s: &String) -> String {
    s.trim().to_string()
}
pub fn text_reversed(s: &String) -> String {
    s.chars().rev().collect()
}
pub fn text_is_empty(s: &String) -> bool {
    s.is_empty()
}
pub fn text_contains(s: &String, part: String) -> bool {
    s.contains(&part)
}
pub fn text_starts_with(s: &String, part: String) -> bool {
    s.starts_with(&part)
}
pub fn text_ends_with(s: &String, part: String) -> bool {
    s.ends_with(&part)
}
pub fn text_split(s: &String, sep: String) -> Vec<String> {
    if sep.is_empty() {
        return text_characters(s);
    }
    s.split(&sep).map(|x| x.to_string()).collect()
}
pub fn text_replace(s: &String, from: String, to: String) -> String {
    if from.is_empty() { s.clone() } else { s.replace(&from, &to) }
}
pub fn text_to_number(s: &String) -> Option<i64> {
    s.trim().replace('_', "").parse().ok()
}
pub fn text_to_decimal(s: &String) -> Option<f64> {
    s.trim().parse().ok()
}
pub fn text_characters(s: &String) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}
pub fn text_lines(s: &String) -> Vec<String> {
    s.lines().map(|x| x.to_string()).collect()
}
pub fn text_words(s: &String) -> Vec<String> {
    s.split_whitespace().map(|x| x.to_string()).collect()
}
pub fn text_repeat(s: &String, n: i64) -> String {
    s.repeat(n.max(0) as usize)
}
pub fn text_at(s: &String, i: i64) -> String {
    let chars: Vec<char> = s.chars().collect();
    let idx = position(chars.len(), i, "text");
    chars[idx].to_string()
}

// -------------------------------------------------------------------- lists

fn position(len: usize, i: i64, what: &str) -> usize {
    let real = if i < 0 { len as i64 + i } else { i };
    if real < 0 || real >= len as i64 {
        panic!(
            "position {i} is outside the {what}, which has {len} item(s); positions start at 0, and -1 means the last one"
        );
    }
    real as usize
}

pub fn list_at<T: Clone>(v: &Vec<T>, i: i64) -> T {
    v[position(v.len(), i, "list")].clone()
}
pub fn list_at_mut<T>(v: &mut Vec<T>, i: i64) -> &mut T {
    let idx = position(v.len(), i, "list");
    &mut v[idx]
}
pub fn list_length<T>(v: &Vec<T>) -> i64 {
    v.len() as i64
}
pub fn list_is_empty<T>(v: &Vec<T>) -> bool {
    v.is_empty()
}
pub fn list_add<T>(v: &mut Vec<T>, x: T) {
    v.push(x)
}
pub fn list_remove<T>(v: &mut Vec<T>, i: i64) -> T {
    let idx = position(v.len(), i, "list");
    v.remove(idx)
}
pub fn list_insert<T>(v: &mut Vec<T>, i: i64, x: T) {
    let idx = if i as usize == v.len() { v.len() } else { position(v.len(), i, "list") };
    v.insert(idx, x)
}
pub fn list_clear<T>(v: &mut Vec<T>) {
    v.clear()
}
pub fn list_sort<T: PartialOrd>(v: &mut Vec<T>) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
}
pub fn list_first<T: Clone>(v: &Vec<T>) -> Option<T> {
    v.first().cloned()
}
pub fn list_last<T: Clone>(v: &Vec<T>) -> Option<T> {
    v.last().cloned()
}
pub fn list_contains<T: PartialEq>(v: &Vec<T>, x: T) -> bool {
    v.contains(&x)
}
pub fn list_index_of<T: PartialEq>(v: &Vec<T>, x: T) -> Option<i64> {
    v.iter().position(|y| *y == x).map(|i| i as i64)
}
pub fn list_sum<T: Copy + std::iter::Sum<T>>(v: &Vec<T>) -> T {
    v.iter().copied().sum()
}
pub trait AsDecimal {
    fn as_decimal(&self) -> f64;
}
impl AsDecimal for i64 {
    fn as_decimal(&self) -> f64 {
        *self as f64
    }
}
impl AsDecimal for f64 {
    fn as_decimal(&self) -> f64 {
        *self
    }
}
pub fn list_average<T: AsDecimal>(v: &Vec<T>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().map(|x| x.as_decimal()).sum::<f64>() / v.len() as f64
}
pub fn list_max<T: PartialOrd + Clone>(v: &Vec<T>) -> Option<T> {
    let mut best: Option<&T> = None;
    for x in v {
        if best.is_none_or(|b| x > b) {
            best = Some(x);
        }
    }
    best.cloned()
}
pub fn list_min<T: PartialOrd + Clone>(v: &Vec<T>) -> Option<T> {
    let mut best: Option<&T> = None;
    for x in v {
        if best.is_none_or(|b| x < b) {
            best = Some(x);
        }
    }
    best.cloned()
}
pub fn list_sorted<T: PartialOrd + Clone>(v: &Vec<T>) -> Vec<T> {
    let mut c = v.clone();
    list_sort(&mut c);
    c
}
pub fn list_reversed<T: Clone>(v: &Vec<T>) -> Vec<T> {
    v.iter().rev().cloned().collect()
}
pub fn list_join<T: Show>(v: &Vec<T>, sep: String) -> String {
    v.iter().map(|x| x.show()).collect::<Vec<_>>().join(&sep)
}
pub fn list_take<T: Clone>(v: &Vec<T>, n: i64) -> Vec<T> {
    v.iter().take(n.max(0) as usize).cloned().collect()
}
pub fn list_skip<T: Clone>(v: &Vec<T>, n: i64) -> Vec<T> {
    v.iter().skip(n.max(0) as usize).cloned().collect()
}
pub fn list_concat<T>(mut a: Vec<T>, b: Vec<T>) -> Vec<T> {
    a.extend(b);
    a
}
pub fn list_map<T: Clone, U>(v: &Vec<T>, f: impl Fn(T) -> U) -> Vec<U> {
    v.iter().cloned().map(f).collect()
}
pub fn list_keep<T: Clone>(v: &Vec<T>, f: impl Fn(T) -> bool) -> Vec<T> {
    v.iter().filter(|x| f((*x).clone())).cloned().collect()
}
pub fn list_any<T: Clone>(v: &Vec<T>, f: impl Fn(T) -> bool) -> bool {
    v.iter().cloned().any(f)
}
pub fn list_all<T: Clone>(v: &Vec<T>, f: impl Fn(T) -> bool) -> bool {
    v.iter().cloned().all(f)
}
pub fn list_count<T: Clone>(v: &Vec<T>, f: impl Fn(T) -> bool) -> i64 {
    v.iter().filter(|x| f((*x).clone())).count() as i64
}
pub fn list_find<T: Clone>(v: &Vec<T>, f: impl Fn(T) -> bool) -> Option<T> {
    v.iter().find(|x| f((*x).clone())).cloned()
}

// --------------------------------------------------------------------- maps

pub fn map_of<K: Ord, V>(entries: Vec<(K, V)>) -> BTreeMap<K, V> {
    entries.into_iter().collect()
}
pub fn map_index<K: Ord + Show, V: Clone>(m: &BTreeMap<K, V>, k: &K) -> V {
    match m.get(k) {
        Some(v) => v.clone(),
        None => panic!("the map has no key {}", k.show_inner()),
    }
}
pub fn map_at_mut<'a, K: Ord + Show, V>(m: &'a mut BTreeMap<K, V>, k: &K) -> &'a mut V {
    let shown = k.show_inner();
    match m.get_mut(k) {
        Some(v) => v,
        None => panic!("the map has no key {shown}"),
    }
}
pub fn map_length<K, V>(m: &BTreeMap<K, V>) -> i64 {
    m.len() as i64
}
pub fn map_is_empty<K, V>(m: &BTreeMap<K, V>) -> bool {
    m.is_empty()
}
pub fn map_get<K: Ord, V: Clone>(m: &BTreeMap<K, V>, k: K) -> Option<V> {
    m.get(&k).cloned()
}
pub fn map_set<K: Ord, V>(m: &mut BTreeMap<K, V>, k: K, v: V) {
    m.insert(k, v);
}
pub fn map_has<K: Ord, V>(m: &BTreeMap<K, V>, k: K) -> bool {
    m.contains_key(&k)
}
pub fn map_remove<K: Ord, V>(m: &mut BTreeMap<K, V>, k: K) {
    m.remove(&k);
}
pub fn map_keys<K: Clone, V>(m: &BTreeMap<K, V>) -> Vec<K> {
    m.keys().cloned().collect()
}
pub fn map_values<K, V: Clone>(m: &BTreeMap<K, V>) -> Vec<V> {
    m.values().cloned().collect()
}

// ------------------------------------------------------------------ numbers

pub fn num_to_decimal(n: &i64) -> f64 {
    *n as f64
}
pub fn num_abs(n: &i64) -> i64 {
    n.abs()
}
pub fn num_pow(n: &i64, p: i64) -> i64 {
    if p < 0 {
        panic!("a whole Number can't be raised to a negative power; use Decimal for that");
    }
    match n.checked_pow(p as u32) {
        Some(v) => v,
        None => panic!("attempt to multiply with overflow"),
    }
}
pub fn num_is_even(n: &i64) -> bool {
    n % 2 == 0
}
pub fn num_is_odd(n: &i64) -> bool {
    n % 2 != 0
}
pub fn dec_round(d: &f64) -> i64 {
    d.round() as i64
}
pub fn dec_floor(d: &f64) -> i64 {
    d.floor() as i64
}
pub fn dec_ceil(d: &f64) -> i64 {
    d.ceil() as i64
}
pub fn dec_sqrt(d: &f64) -> f64 {
    d.sqrt()
}
pub fn dec_abs(d: &f64) -> f64 {
    d.abs()
}
pub fn dec_pow(d: &f64, p: f64) -> f64 {
    d.powf(p)
}
pub fn dec_round_to(d: &f64, places: i64) -> f64 {
    let f = 10f64.powi(places.clamp(0, 15) as i32);
    (d * f).round() / f
}

// -------------------------------------------------------------------- maybe

pub fn maybe_or<T: Clone>(m: &Option<T>, fallback: T) -> T {
    m.clone().unwrap_or(fallback)
}
pub fn maybe_is_something<T>(m: &Option<T>) -> bool {
    m.is_some()
}
pub fn maybe_is_nothing<T>(m: &Option<T>) -> bool {
    m.is_none()
}

// ------------------------------------------------------------------- python

#[cfg(feature = "python")]
mod python;
#[cfg(feature = "python")]
pub use python::*;
