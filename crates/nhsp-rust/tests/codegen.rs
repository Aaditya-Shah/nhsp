//! The generated Rust must stay safe and readable.

fn make_rust(src: &str) -> String {
    let (p, info) = nhsp_front::compile_front(src).expect("program should check");
    nhsp_rust::generate(&p, &info, "test.nhsp").rust
}

#[test]
fn no_unsafe_code_by_default() {
    let rust = make_rust("show \"hi\"\n");
    assert!(rust.contains("#![forbid(unsafe_code)]"));
    assert!(!rust.contains("unsafe {"));
}

#[test]
fn c_libraries_are_fenced_off() {
    let rust = make_rust("allow c\nuse c library \"m\"\n  to cbrt(x: Decimal) -> Decimal\nshow cbrt(8)\n");
    assert!(rust.contains("#![deny(unsafe_code)]"));
    assert!(rust.contains("#[allow(unsafe_code)]\nmod nhsp_c_m"));
}

#[test]
fn whole_number_division_gives_decimal() {
    let rust = make_rust("show 7 / 2\n");
    assert!(rust.contains("as f64"), "{rust}");
}

#[test]
fn failures_propagate_with_question_mark() {
    let rust = make_rust("to f() -> Number, can fail\n  give 1\nto g() -> Number, can fail\n  give f() + 1\n");
    assert!(rust.contains("f()?"), "{rust}");
}

#[test]
fn rust_keywords_are_escaped() {
    let rust = make_rust("let type = 1\nshow type\n");
    assert!(rust.contains("r#type"), "{rust}");
}

#[test]
fn line_map_matches_output() {
    let (p, info) = nhsp_front::compile_front("let a = 1\nshow a\n").unwrap();
    let out = nhsp_rust::generate(&p, &info, "t.nhsp");
    assert_eq!(out.line_map.len(), out.rust.lines().count());
    assert!(out.line_map.iter().any(|p| p.line == 2));
}
