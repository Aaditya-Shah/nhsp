//! Builds and runs the examples with the real `nhsp` command and compares
//! what they print with examples/expected/. Needs Rust (cargo) on the PATH.
//! Set NHSP_SKIP_E2E=1 to skip.

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn examples_print_what_they_should() {
    if std::env::var_os("NHSP_SKIP_E2E").is_some() {
        return;
    }
    let home = std::env::var_os("NHSP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("nhsp-home"));
    let expected_dir = root().join("examples/expected");
    let mut failures = Vec::new();
    let mut ran = 0;
    for entry in std::fs::read_dir(&expected_dir).unwrap() {
        let exp_path = entry.unwrap().path();
        let stem = exp_path.file_stem().unwrap().to_string_lossy().to_string();
        if cfg!(windows) && stem.contains("c_library") {
            continue;
        }
        let file = root().join("examples").join(format!("{stem}.nhsp"));
        let out = Command::new(env!("CARGO_BIN_EXE_nhsp"))
            .arg("run")
            .arg(&file)
            .env("NHSP_HOME", &home)
            .current_dir(std::env::temp_dir())
            .output()
            .expect("run nhsp");
        let got = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        let want = std::fs::read_to_string(&exp_path).unwrap().replace("\r\n", "\n");
        if !out.status.success() || got != want {
            failures.push(format!(
                "{stem}: exit {:?}\n--- expected\n{want}\n--- got\n{got}\n--- errors\n{}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        ran += 1;
    }
    assert!(ran >= 10, "only {ran} examples ran");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn test_blocks_run() {
    if std::env::var_os("NHSP_SKIP_E2E").is_some() {
        return;
    }
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("nhsp-home");
    let out = Command::new(env!("CARGO_BIN_EXE_nhsp"))
        .arg("test")
        .arg(root().join("examples/11_tests.nhsp"))
        .env("NHSP_HOME", std::env::var_os("NHSP_HOME").map(PathBuf::from).unwrap_or(home))
        .output()
        .expect("run nhsp");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn check_reports_problems_with_fix() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let bad = dir.join("bad.nhsp");
    std::fs::write(&bad, "let total = 5\nshow totl\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nhsp")).arg("check").arg(&bad).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(err.contains("Did you mean `total`"), "{err}");
}
