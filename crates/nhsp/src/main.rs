//! `nhsp`: the command for building, running and testing NHSP programs.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nhsp_front::Diag;
use nhsp_front::ast::{Pos, Program, Use};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The runtime library travels inside the `nhsp` program and is written to
/// disk the first time it's needed.
const STD_FILES: &[(&str, &str)] = &[
    ("Cargo.toml", include_str!("../../nhsp-std/Cargo.toml")),
    ("src/lib.rs", include_str!("../../nhsp-std/src/lib.rs")),
    ("src/ui.rs", include_str!("../../nhsp-std/src/ui.rs")),
    ("src/python.rs", include_str!("../../nhsp-std/src/python.rs")),
];

const HELP: &str = "\
Nex Hunter Sky Portal (NHSP) - an easy language that reads like English and runs at Rust speed.

Usage:
  nhsp run <file.nhsp> [inputs...]   Build and run a program
  nhsp build <file.nhsp> [options]   Make a fast, standalone program file
      -o <name>                      Name of the program file to make
      --target <rust-target>         Build for another system, e.g. wasm32-wasip1
  nhsp check <file.nhsp>             Look for mistakes without building
  nhsp test <file.nhsp>              Run the `test` blocks in a file
  nhsp rust <file.nhsp>              Show the Rust code NHSP writes for a file
  nhsp new <name>                    Start a new project folder
  nhsp repl                          Try NHSP one line at a time
  nhsp version                       Show the version

Add --verbose to see the Rust compiler's own output.
NHSP needs Rust installed (one command from https://rustup.rs).
";

fn color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn say_problem(msg: &str) {
    if color() {
        eprintln!("\x1b[31;1mproblem\x1b[0m: {msg}");
    } else {
        eprintln!("problem: {msg}");
    }
}

fn note(msg: &str) {
    if color() {
        eprintln!("\x1b[2m{msg}\x1b[0m");
    } else {
        eprintln!("{msg}");
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "--verbose");
    args.retain(|a| a != "--verbose");
    let opts = Opts { verbose };
    let code = match args.first().map(|s| s.as_str()) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print!("{HELP}");
            0
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("nhsp {VERSION} (Nex Hunter Sky Portal)");
            0
        }
        Some("run") => cmd_run(&args[1..], &opts),
        Some("build") => cmd_build(&args[1..], &opts),
        Some("check") => cmd_check(&args[1..]),
        Some("rust") => cmd_rust(&args[1..]),
        Some("test") => cmd_test(&args[1..], &opts),
        Some("new") => cmd_new(&args[1..]),
        Some("repl") => cmd_repl(&opts),
        Some(f) if f.ends_with(".nhsp") => cmd_run(&args[..], &opts),
        Some(other) => {
            say_problem(&format!("I don't know the command `{other}`"));
            eprint!("\n{HELP}");
            2
        }
    };
    std::process::exit(code);
}

struct Opts {
    verbose: bool,
}

// ------------------------------------------------------------------- loading

struct Loaded {
    program: Program,
    files: Vec<(String, String)>,
}

fn print_diags(diags: &[Diag], files: &[(String, String)]) {
    let c = color();
    for d in diags {
        eprintln!("{}", d.render_in(files, c));
    }
    if diags.len() > 1 {
        say_problem(&format!("{} problems found", diags.len()));
    }
}

fn load(path: &Path) -> Result<Loaded, ()> {
    let mut files: Vec<(String, String)> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let program = load_file(path, &mut files, &mut seen)?;
    Ok(Loaded { program, files })
}

fn load_file(path: &Path, files: &mut Vec<(String, String)>, seen: &mut Vec<PathBuf>) -> Result<Program, ()> {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            say_problem(&format!("couldn't read {}: {e}", path.display()));
            return Err(());
        }
    };
    let id = files.len() as u16;
    files.push((path.display().to_string(), src.clone()));
    seen.push(std::fs::canonicalize(path).unwrap_or(path.to_path_buf()));
    let mut program = match nhsp_front::parser::parse_file(&src, id) {
        Ok(p) => p,
        Err(d) => {
            print_diags(&[d], files);
            return Err(());
        }
    };
    let uses = std::mem::take(&mut program.uses);
    for u in uses {
        if let Use::File { path: rel, pos } = &u {
            let base = path.parent().unwrap_or(Path::new("."));
            let target = base.join(rel);
            let canon = std::fs::canonicalize(&target).unwrap_or(target.clone());
            if seen.contains(&canon) {
                continue;
            }
            if !target.exists() {
                print_diags(
                    &[Diag::new(*pos, format!("I can't find the file \"{rel}\""))
                        .hint("The path is relative to this file's folder")],
                    files,
                );
                return Err(());
            }
            let sub = load_file(&target, files, seen)?;
            if let Some(s) = sub.main.first() {
                print_diags(
                    &[Diag::new(s.pos, "A file that is used by another file can only hold `to`, `thing`, `choice`, `test` and `use` lines")
                        .hint("Move this line into a function, or into the main file")],
                    files,
                );
                return Err(());
            }
            program.items.extend(sub.items);
            program.uses.extend(sub.uses);
            for (a, p) in sub.allows {
                if !program.allows.iter().any(|(x, _)| *x == a) {
                    print_diags(
                        &[Diag::new(
                            p,
                            format!("This helper file asks for `allow {a}`, but the main file doesn't allow it"),
                        )
                        .hint(format!("If you trust it, add `allow {a}` to the top of the main file"))],
                        files,
                    );
                    return Err(());
                }
            }
        } else {
            program.uses.push(u);
        }
    }
    Ok(program)
}

// ---------------------------------------------------------------- the project

fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("NHSP_HOME") {
        return PathBuf::from(h);
    }
    let base = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(".nhsp")
}

fn write_if_changed(path: &Path, content: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(content) {
        return Ok(());
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(path, content)
}

fn ensure_std(home: &Path) -> std::io::Result<PathBuf> {
    let dir = home.join("std").join(VERSION);
    for (name, content) in STD_FILES {
        write_if_changed(&dir.join(name), content)?;
    }
    Ok(dir)
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn crate_name(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "program".into());
    let mut n: String =
        stem.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) || n.starts_with('_') {
        n = format!("app_{n}");
    }
    if matches!(n.as_str(), "test" | "nhsp_std" | "std" | "core") {
        n = format!("app_{n}");
    }
    n
}

struct Prepared {
    dir: PathBuf,
    bin: String,
    target_dir: PathBuf,
    line_map: Vec<Pos>,
    files: Vec<(String, String)>,
}

fn prepare(path: &Path, quiet: bool) -> Result<Prepared, i32> {
    let loaded = load(path).map_err(|_| 1)?;
    let info = match nhsp_front::check(&loaded.program) {
        Ok(i) => i,
        Err(diags) => {
            print_diags(&diags, &loaded.files);
            return Err(1);
        }
    };
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let out = nhsp_rust::generate(&loaded.program, &info, &name);
    if !out.trusted.is_empty() && !quiet {
        note(&format!(
            "note: this program uses outside code ({}). NHSP's safety checks cover NHSP code, not what that code does.",
            out.trusted.join(", ")
        ));
    }
    let home = home();
    let std_dir = ensure_std(&home).map_err(|e| {
        say_problem(&format!("couldn't set up {}: {e}", home.display()));
        1
    })?;
    let abs = std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let bin = crate_name(path);
    let dir = home.join("projects").join(format!("{bin}-{:016x}", fnv(&abs.display().to_string())));
    let features: Vec<String> = out.features.iter().map(|f| format!("{f:?}")).collect();
    let mut deps = format!(
        "nhsp-std = {{ path = {:?}, features = [{}] }}\n",
        std_dir.display().to_string().replace('\\', "/"),
        features.join(", ")
    );
    for (n, v) in &out.rust_deps {
        deps.push_str(&format!("{n} = {v:?}\n"));
    }
    let manifest = format!(
        "[package]\nname = \"{bin}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"{bin}\"\npath = \"src/main.rs\"\n\n[dependencies]\n{deps}\n[profile.dev.package.\"*\"]\nopt-level = 2\n\n[profile.release]\nopt-level = 3\nlto = true\ncodegen-units = 1\nstrip = true\noverflow-checks = true\n\n[workspace]\n"
    );
    let res = write_if_changed(&dir.join("Cargo.toml"), &manifest)
        .and_then(|_| write_if_changed(&dir.join("src/main.rs"), &out.rust));
    if let Err(e) = res {
        say_problem(&format!("couldn't write the build files: {e}"));
        return Err(1);
    }
    Ok(Prepared { dir, bin, target_dir: home.join("target"), line_map: out.line_map, files: loaded.files })
}

fn cargo_available() -> bool {
    // Only a missing program counts; a slow or busy toolchain shouldn't look "not installed".
    match Command::new("cargo").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status() {
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

fn need_cargo() -> Result<(), i32> {
    if cargo_available() {
        Ok(())
    } else {
        say_problem("NHSP uses Rust's compiler to make programs, and it isn't installed");
        eprintln!("  = fix: install Rust with one command from https://rustup.rs, open a new terminal, then try again");
        Err(1)
    }
}

/// Run cargo and turn its errors back into NHSP lines.
fn cargo(p: &Prepared, sub: &str, extra: &[String], opts: &Opts) -> Result<(), i32> {
    let first = !p.target_dir.exists();
    if first {
        note(
            "Building for the first time: Rust downloads and compiles NHSP's libraries once, so this takes a minute or two...",
        );
    }
    let mut cmd = Command::new("cargo");
    cmd.arg(sub)
        .arg("--manifest-path")
        .arg(p.dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&p.target_dir)
        .arg("--message-format=short")
        .args(extra);
    if !opts.verbose {
        cmd.arg("--quiet");
    }
    let out = cmd.stdout(Stdio::inherit()).stderr(Stdio::piped()).output().map_err(|e| {
        say_problem(&format!("couldn't start cargo: {e}"));
        1
    })?;
    let err = String::from_utf8_lossy(&out.stderr);
    if opts.verbose {
        eprint!("{err}");
    }
    if out.status.success() {
        return Ok(());
    }
    if sub == "test" && !err.contains("error[") && !err.contains("error:") {
        return Err(1);
    }
    let mut mapped = 0;
    let c = color();
    for line in err.lines() {
        let line = line.replace("src\\main.rs:", "src/main.rs:");
        if let Some(rest) = line.split("src/main.rs:").nth(1) {
            let mut it = rest.splitn(3, ':');
            let (Some(l), Some(_col), Some(msg)) = (it.next(), it.next(), it.next()) else { continue };
            let msg = msg.trim();
            if !msg.starts_with("error") {
                continue;
            }
            let Ok(l) = l.parse::<usize>() else { continue };
            let pos = p.line_map.get(l.saturating_sub(1)).copied().unwrap_or_default();
            let msg =
                msg.trim_start_matches("error").trim_start_matches(|c: char| c != ':').trim_start_matches(':').trim();
            if pos.line > 0 {
                let d = Diag::new(Pos { col: 1, ..pos }, format!("Rust found a mistake here that NHSP's checker missed: {msg}"))
                    .hint("This often means a value from a Rust crate or Python isn't the type the code expects. Run with --verbose to see Rust's full message");
                eprintln!("{}", d.render_in(&p.files, c));
            } else {
                say_problem(&format!("Rust found a mistake in the generated code: {msg}"));
            }
            mapped += 1;
        }
    }
    if mapped == 0 {
        say_problem("the build failed; here is what Rust said:");
        eprint!("{err}");
    } else if !opts.verbose {
        note("(If you think NHSP should have caught this, please report it with the file that caused it.)");
    }
    Err(1)
}

fn file_arg(args: &[String], cmd: &str) -> Result<PathBuf, i32> {
    match args.first() {
        Some(f) => {
            let p = PathBuf::from(f);
            if !p.exists() {
                say_problem(&format!("the file {f} doesn't exist"));
                return Err(1);
            }
            Ok(p)
        }
        None => {
            say_problem(&format!("tell me which file to use, like `nhsp {cmd} hello.nhsp`"));
            Err(2)
        }
    }
}

fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

// ------------------------------------------------------------------ commands

fn cmd_check(args: &[String]) -> i32 {
    let path = match file_arg(args, "check") {
        Ok(p) => p,
        Err(c) => return c,
    };
    let Ok(loaded) = load(&path) else { return 1 };
    match nhsp_front::check(&loaded.program) {
        Ok(_) => {
            println!("No problems found in {}.", path.display());
            0
        }
        Err(d) => {
            print_diags(&d, &loaded.files);
            1
        }
    }
}

fn cmd_rust(args: &[String]) -> i32 {
    let path = match file_arg(args, "rust") {
        Ok(p) => p,
        Err(c) => return c,
    };
    let Ok(loaded) = load(&path) else { return 1 };
    match nhsp_front::check(&loaded.program) {
        Ok(info) => {
            let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            print!("{}", nhsp_rust::generate(&loaded.program, &info, &name).rust);
            0
        }
        Err(d) => {
            print_diags(&d, &loaded.files);
            1
        }
    }
}

fn cmd_run(args: &[String], opts: &Opts) -> i32 {
    let path = match file_arg(args, "run") {
        Ok(p) => p,
        Err(c) => return c,
    };
    if let Err(c) = need_cargo() {
        return c;
    }
    let p = match prepare(&path, false) {
        Ok(p) => p,
        Err(c) => return c,
    };
    if let Err(c) = cargo(&p, "build", &[], opts) {
        return c;
    }
    let bin = p.target_dir.join("debug").join(exe(&p.bin));
    match Command::new(&bin).args(&args[1..]).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            say_problem(&format!("couldn't start the program: {e}"));
            1
        }
    }
}

fn cmd_build(args: &[String], opts: &Opts) -> i32 {
    let path = match file_arg(args, "build") {
        Ok(p) => p,
        Err(c) => return c,
    };
    let mut output: Option<String> = None;
    let mut target: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                output = args.get(i + 1).cloned();
                i += 1;
            }
            "--target" => {
                target = args.get(i + 1).cloned();
                i += 1;
            }
            other => {
                say_problem(&format!("I don't know the option `{other}`"));
                return 2;
            }
        }
        i += 1;
    }
    if let Err(c) = need_cargo() {
        return c;
    }
    let p = match prepare(&path, false) {
        Ok(p) => p,
        Err(c) => return c,
    };
    let mut extra = vec!["--release".to_string()];
    if let Some(t) = &target {
        extra.push("--target".into());
        extra.push(t.clone());
    }
    note("Building an optimized program...");
    if let Err(c) = cargo(&p, "build", &extra, opts) {
        return c;
    }
    let (built, ext) = match &target {
        Some(t) => {
            let dir = p.target_dir.join(t).join("release");
            if t.starts_with("wasm32") {
                (dir.join(format!("{}.wasm", p.bin)), ".wasm")
            } else if t.contains("windows") {
                (dir.join(format!("{}.exe", p.bin)), ".exe")
            } else {
                (dir.join(&p.bin), "")
            }
        }
        None => (p.target_dir.join("release").join(exe(&p.bin)), if cfg!(windows) { ".exe" } else { "" }),
    };
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "program".into());
    let dest = PathBuf::from(output.unwrap_or_else(|| format!("{stem}{ext}")));
    if let Err(e) = std::fs::copy(&built, &dest) {
        say_problem(&format!("couldn't copy the program to {}: {e}", dest.display()));
        return 1;
    }
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    println!(
        "Made {} ({:.1} MB). It runs on its own, without NHSP or Rust.",
        dest.display(),
        size as f64 / 1_048_576.0
    );
    0
}

fn cmd_test(args: &[String], opts: &Opts) -> i32 {
    let path = match file_arg(args, "test") {
        Ok(p) => p,
        Err(c) => return c,
    };
    if let Err(c) = need_cargo() {
        return c;
    }
    let p = match prepare(&path, false) {
        Ok(p) => p,
        Err(c) => return c,
    };
    match cargo(&p, "test", &[], opts) {
        Ok(()) => {
            println!("All tests passed.");
            0
        }
        Err(c) => {
            say_problem("some tests failed (see above)");
            c
        }
    }
}

fn cmd_new(args: &[String]) -> i32 {
    let Some(name) = args.first() else {
        say_problem("give the project a name, like `nhsp new my_app`");
        return 2;
    };
    let dir = PathBuf::from(name);
    if dir.exists() {
        say_problem(&format!("{name} already exists"));
        return 1;
    }
    let main = format!(
        "-- {name}: made with Nex Hunter Sky Portal (NHSP)\n\nlet name = \"world\"\nshow \"Hello, {{name}}!\"\n\nto add(a: Number, b: Number) -> Number\n  give a + b\n\nshow \"2 + 3 is {{add(2, 3)}}\"\n\ntest \"add works\"\n  expect add(2, 3) is 5\n"
    );
    let res = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(dir.join("main.nhsp"), main))
        .and_then(|_| std::fs::write(dir.join(".gitignore"), "/main\n/main.exe\n"));
    if let Err(e) = res {
        say_problem(&format!("couldn't create {name}: {e}"));
        return 1;
    }
    println!("Made {name}/main.nhsp. Try:\n  cd {name}\n  nhsp run main.nhsp\n  nhsp test main.nhsp");
    0
}

const BLOCK_WORDS: &[&str] = &["if", "while", "for", "repeat", "to", "thing", "choice", "check", "attempt", "test"];

fn cmd_repl(opts: &Opts) -> i32 {
    if let Err(c) = need_cargo() {
        return c;
    }
    println!("NHSP {VERSION} - type a line and press Enter. Blocks end with an empty line. Type `exit` to leave.");
    println!("(Each line rebuilds the program, so random numbers and `ask` repeat. Values show automatically.)");
    let dir = home().join("repl");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("repl.nhsp");
    let mut history: Vec<String> = Vec::new();
    let mut shown = 0usize;
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("nhsp> ");
        let _ = std::io::stdout().flush();
        let Some(Ok(first)) = lines.next() else { break };
        let t = first.trim();
        if t.is_empty() {
            continue;
        }
        if t == "exit" || t == "quit" {
            break;
        }
        let mut entry = first.clone();
        let word = t.split_whitespace().next().unwrap_or("");
        if BLOCK_WORDS.contains(&word) {
            loop {
                print!("...   ");
                let _ = std::io::stdout().flush();
                match lines.next() {
                    Some(Ok(l)) if !l.trim().is_empty() => {
                        entry.push('\n');
                        entry.push_str(&l);
                    }
                    _ => break,
                }
            }
        }
        let single = !entry.contains('\n');
        let starts_kw = nhsp_front::parser::RESERVED.contains(&word) || word == "use" || word == "allow";
        let mut candidates = Vec::new();
        if single && !starts_kw && !t.contains(" = ") {
            candidates.push(format!("show {t}"));
        }
        candidates.push(entry.clone());
        let mut done = false;
        for (ci, cand) in candidates.iter().enumerate() {
            let mut src = history.join("\n");
            src.push('\n');
            src.push_str(cand);
            src.push('\n');
            let quiet_check = ci + 1 < candidates.len();
            let parsed =
                nhsp_front::parser::parse(&src).map_err(|d| vec![d]).and_then(|p| nhsp_front::check(&p).map(|_| p));
            if let Err(d) = &parsed {
                if quiet_check {
                    continue;
                }
                print_diags(d, &[("repl".into(), src.clone())]);
                break;
            }
            let _ = std::fs::write(&file, &src);
            let p = match prepare(&file, true) {
                Ok(p) => p,
                Err(_) => break,
            };
            if cargo(&p, "build", &[], opts).is_err() {
                break;
            }
            let bin = p.target_dir.join("debug").join(exe(&p.bin));
            let out = Command::new(&bin).stdin(Stdio::null()).output();
            match out {
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stdout).to_string();
                    if text.len() >= shown {
                        print!("{}", &text[shown..]);
                    } else {
                        print!("{text}");
                    }
                    eprint!("{}", String::from_utf8_lossy(&o.stderr));
                    if o.status.success() {
                        shown = text.len();
                        history.push(cand.clone());
                    }
                }
                Err(e) => say_problem(&format!("couldn't run: {e}")),
            }
            done = true;
            break;
        }
        let _ = done;
    }
    0
}
