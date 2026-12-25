# Nex Hunter Sky Portal (NHSP)

**A programming language that reads like plain English and runs at Rust speed.**

NHSP has a small, perfectly regular grammar: every idea has exactly one way to be written, there are no
exceptions to learn, and the compiler explains every mistake in plain words with a fix. That makes it easy
for people to learn and easy for AI tools to write correctly. Under the hood, NHSP turns your program into
safe Rust, so the result is a fast, standalone program for Windows, Linux or macOS.

```nhsp
-- A bank account, in NHSP
thing Account
  owner: Text
  balance: Decimal

  to withdraw(amount: Decimal), can fail
    if amount > me.balance
      fail "Not enough money: balance is {me.balance}"
    set me.balance = me.balance - amount

var account = Account(owner: "Kabir", balance: 100)
attempt
  account.withdraw(500)
if it fails as problem
  show "Couldn't withdraw: {problem}"
```

```
$ nhsp run account.nhsp
Couldn't withdraw: Not enough money: balance is 100
```

## Why NHSP

| | |
|---|---|
| **Reads like English** | `for each fruit in fruits`, `if age is 18`, `repeat 3 times`, `give total` |
| **One way to say each thing** | `yes`/`no` (never true/false), `is` (never `==`), `set` to change a value. Fewer choices, fewer mistakes |
| **Fast** | Compiles to Rust, so programs run at Rust speed with no garbage collector |
| **Safe by default** | No `null`, no crashes from missing values, no unsafe memory. Errors must be handled. Whole-number overflow is caught |
| **Permissions** | A program can't touch files, the network, other programs or environment variables unless its first lines say `allow files` (and so on) |
| **Friendly errors** | Every problem shows the line, what's wrong and how to fix it, with "Did you mean...?" suggestions |
| **Built-in app kit** | `window`, `button`, `input`, `slider` and more make good-looking desktop apps in a few lines |
| **Uses other languages** | Any Rust crate (`use rust "fastrand"`), C libraries (`use c library "m"`) and Python modules (`use python "statistics"`) |

## NHSP next to Rust

<table>
<tr><th>NHSP</th><th>The Rust it becomes (simplified)</th></tr>
<tr><td>

```nhsp
let marks = [72, 95, 58, 81]
let passed = marks.keep(m -> m >= 60)
show "Passed: {passed}"
show "Average: {marks.average()}"
```

</td><td>

```rust
let marks = vec![72_i64, 95, 58, 81];
let passed: Vec<i64> = marks.iter()
    .cloned().filter(|m| *m >= 60).collect();
println!("Passed: {:?}", passed);
let avg = marks.iter().sum::<i64>() as f64
    / marks.len() as f64;
println!("Average: {}", avg);
```

</td></tr>
<tr><td>

```nhsp
to divide(a: Decimal, b: Decimal) -> Decimal, can fail
  if b is 0
    fail "can't divide by zero"
  give a / b
```

</td><td>

```rust
fn divide(a: f64, b: f64) -> Result<f64, String> {
    if b == 0.0 {
        return Err("can't divide by zero".into());
    }
    Ok(a / b)
}
```

</td></tr>
</table>

Run `nhsp rust yourfile.nhsp` to see the exact Rust for any program.

## Apps in a few lines

```nhsp
var clicks = 0
window "Counter", size 420 by 340
  title "Counter"
  text "You clicked {clicks} times"
  row
    button "Add one" -> set clicks = clicks + 1
    button "Reset" -> set clicks = 0
```

<p>
<img src="docs/screenshots/counter.png" width="260" alt="Counter app">
<img src="docs/screenshots/17_todo_app.png" width="260" alt="To-do app">
<img src="docs/screenshots/20_bmi_app.png" width="260" alt="BMI calculator app">
</p>

## Install

1. Install Rust (one command): <https://rustup.rs>
2. Download `nhsp` for your system from the Releases page, unzip it, and put it on your PATH.
   Or build it yourself: `cargo install --path crates/nhsp`

```
nhsp new my_app          make a project
nhsp run main.nhsp       build and run
nhsp build main.nhsp     make a fast standalone program
nhsp test main.nhsp      run the test blocks
nhsp check main.nhsp     look for mistakes only
nhsp repl                try it line by line
```

The first build takes a minute or two while Rust compiles NHSP's library; after that builds are quick.

## Learn

- [Language guide](docs/GUIDE.md): a tour of everything, with examples
- [Grammar spec](docs/SPEC.md): the complete, exact rules (also used by AI tools)
- [AGENTS.md](AGENTS.md): how AI coding tools should write NHSP and work on this repo
- [examples/](examples): 20 small programs, from hello world to desktop apps

## What's real today, and what's next

This is version 0.1. Honest status:

- **Works now:** the full language above, the compiler, permissions, tests, the app kit, Rust crates, C
  libraries (numbers only), Python modules (through a simple bridge that starts Python for each call),
  splitting programs across files, builds for Windows, Linux, macOS and WebAssembly (WASI).
- **Rust must be installed** to build programs. The programs you build don't need it.
- **The compiler checks a lot, not everything.** Its strict grammar and type checks catch most mistakes before
  your program runs, but no compiler can catch a wrong idea (a logic mistake). Tests help with those.
- **"Grows with its community"** means packages and plugins, not a language that rewrites itself. See the
  [roadmap](ROADMAP.md).
- **Next:** a package registry, a faster Python bridge, Android and iOS apps, a web playground, and later a
  compiler that goes straight to machine code without Rust.

## Contributing

Pull requests are welcome. `main` is protected: every change goes through a pull request that must pass the
build and all tests on Windows, Linux and macOS. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Created by **Aaditya Shah**
- LinkedIn: <https://www.linkedin.com/in/skillaaditya/>
- GitHub: <https://github.com/Aaditya-Shah>

## License

Dual licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your choice.
