//! Each mistake should give a clear message that says how to fix it.

fn first_error(src: &str) -> String {
    match nhsp_front::compile_front(src) {
        Ok(_) => panic!("expected a problem in:\n{src}"),
        Err(d) => {
            let d = &d[0];
            format!("{} | {}", d.msg, d.hint.clone().unwrap_or_default())
        }
    }
}

fn ok(src: &str) {
    if let Err(d) = nhsp_front::compile_front(src) {
        panic!("unexpected problem: {:?}\nin:\n{src}", d);
    }
}

#[test]
fn equals_sign_compare_is_explained() {
    assert!(first_error("let a = 1\nif a == 1\n  show a\n").contains("is"));
}

#[test]
fn changing_needs_set() {
    assert!(first_error("var a = 1\na = 2\n").contains("set"));
}

#[test]
fn let_cannot_change() {
    let e = first_error("let a = 1\nset a = 2\n");
    assert!(e.contains("let") && e.contains("var"), "{e}");
}

#[test]
fn unknown_name_suggests() {
    let e = first_error("let count = 1\nshow cuont\n");
    assert!(e.contains("Did you mean `count`"), "{e}");
}

#[test]
fn type_mismatch_hint() {
    let e = first_error("let n: Number = \"five\"\n");
    assert!(e.contains("should be Number"), "{e}");
}

#[test]
fn permissions_are_required() {
    let e = first_error("attempt\n  show read_file(\"a.txt\")\nif it fails\n  show problem\n");
    assert!(e.contains("allow files"), "{e}");
}

#[test]
fn can_fail_must_be_handled() {
    let e = first_error("to f() -> Number, can fail\n  fail \"no\"\n\nto g() -> Number\n  give f()\n");
    assert!(e.contains("can fail"), "{e}");
}

#[test]
fn missing_give_is_found() {
    let e = first_error("to f(x: Number) -> Number\n  if x > 0\n    give 1\n");
    assert!(e.contains("without `give`"), "{e}");
}

#[test]
fn true_is_not_a_word() {
    let e = first_error("let a = true\n");
    assert!(e.contains("yes and no"), "{e}");
}

#[test]
fn inputs_are_fixed() {
    let e = first_error("to f(x: Number)\n  set x = 2\n");
    assert!(e.contains("input"), "{e}");
}

#[test]
fn wrong_type_names_get_hints() {
    let e = first_error("to f(x: int)\n  show x\n");
    assert!(e.contains("Number"), "{e}");
}

#[test]
fn bad_indentation() {
    let e = first_error("if yes\n    show 1\n  show 2\n");
    assert!(e.contains("indentation"), "{e}");
}

#[test]
fn values_alone_do_nothing() {
    let e = first_error("1 + 2\n");
    assert!(e.contains("show"), "{e}");
}

#[test]
fn good_programs_pass() {
    ok("let a = 1\nvar b = 2.5\nset b = b + a\nshow \"{a} {b}\"\n");
    ok("thing P\n  name: Text\n  to hi() -> Text\n    give \"hi {me.name}\"\nlet p = P(name: \"x\")\nshow p.hi()\n");
    ok(
        "choice C\n  A(Number)\n  B\nto f(c: C) -> Number\n  check c\n    when A(n) -> give n\n    when B -> give 0\nshow f(A(3))\n",
    );
    ok("var xs = []\nxs.add(1)\nshow xs.map(x -> x * 2)\n");
    ok("var m: Maybe Number = nothing\nset m = 4\nshow m.or(0)\n");
}

#[test]
fn every_example_checks() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut n = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "nhsp") {
            let src = std::fs::read_to_string(&path).unwrap();
            if src.contains("use file") {
                continue;
            }
            if let Err(d) = nhsp_front::compile_front(&src) {
                panic!("{} has problems: {:?}", path.display(), d);
            }
            n += 1;
        }
    }
    assert!(n >= 15);
}
