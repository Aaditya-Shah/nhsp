# Instructions for AI coding tools

This file tells AI assistants (Claude, Copilot, Cursor and others) how to write NHSP code and how to work on
this repository.

## Writing NHSP programs

Follow [docs/SPEC.md](docs/SPEC.md) exactly. The grammar has one spelling per idea, so there is never a
second style to choose from. The rules people and AIs get wrong most often:

1. Use `yes`/`no`, never `true`/`false`. Use `nothing`, never `null`/`None`.
2. Compare with `is` and `is not`, never `==` or `!=`.
3. Make names with `let` (fixed) or `var` (changeable). Change them only with `set name = value`.
   There is no `+=`.
4. Functions start with `to`, end their header with `-> Type` if they give a value back, and use `give`.
5. Loops are `for each x in list`, `for each i in 1 to 10`, `repeat 3 times`, `repeat forever`,
   `while cond`.
6. Blocks are indentation only. No braces, no colons at the end of lines, no semicolons.
7. Comments start with `--`.
8. An action marked `, can fail` must be called inside `attempt` ... `if it fails`, or inside another
   `can fail` action.
9. Files, network, commands and environment variables need `allow files` / `network` / `run` /
   `environment` at the top.
10. Every `if`/`check` path of a function that gives a value must end with `give` (or `fail`).
11. Functions can't see the main part's variables. Pass them in as inputs.
12. Text joins with `+` or `{...}` inside quotes.

After writing code, run `nhsp check file.nhsp`. Read the `fix:` line of every problem and apply it. Repeat
until it says "No problems found". Then run `nhsp test` if the file has tests. A clean check catches most
mistakes but not wrong logic, so test behaviour too.

## Working on this repository

- `crates/nhsp-front`: lexer, parser, checker. Knows nothing about Rust.
- `crates/nhsp-rust`: turns a checked program into Rust.
- `crates/nhsp-std`: the runtime library generated programs use (embedded into the `nhsp` binary).
- `crates/nhsp`: the command-line tool.
- `examples/`: example programs; `examples/expected/` holds the exact output the tests compare against.

Before you open a pull request:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Rules for changes:
- Keep the grammar regular. A new feature gets one spelling. Don't add synonyms.
- Every new error message says what's wrong in plain words and gives a `fix:` hint.
- Generated Rust must never contain `unsafe` outside the fenced `use c` module.
- Don't add dependencies to `nhsp-front`, `nhsp-rust` or `nhsp`. The compiler has none on purpose.
- Add a test for every bug you fix and every feature you add.
