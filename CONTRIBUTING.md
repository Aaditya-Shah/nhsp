# Contributing to NHSP

Thanks for helping. Every contribution, from a typo fix to a new feature, goes through the same steps.

## How changes get in

1. Fork the repository and create a branch.
2. Make your change, with a test.
3. Run the checks locally:
   ```
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
4. Open a pull request using the template. Describe what changes for someone writing NHSP.
5. CI builds and tests on Windows, Linux and macOS. A maintainer reviews it.

`main` is protected: nothing is pushed to it directly, and a pull request can only be merged when every check
passes and a maintainer has approved it. This is what keeps broken code out.

## What makes a good change

- **One spelling per idea.** NHSP's grammar is deliberately small and regular. Proposals that add a second
  way to write something will be declined; proposals that remove an exception are very welcome.
- **Plain-language errors.** Every compiler message says what's wrong and how to fix it.
- **Safe by default.** Generated code stays free of `unsafe` Rust; new powers (files, network, ...) sit
  behind an `allow` permission.
- **Tests.** Bug fixes come with a test that fails before the fix. New features come with an example in
  `examples/` and its expected output in `examples/expected/`.

## Good first issues

- Better error messages for common mistakes
- New built-in actions on Text, List or Map
- New UI kit widgets
- Editor support (syntax highlighting for VS Code)

## Proposing bigger changes

Open an issue with the "Language proposal" template before writing code for a new keyword or grammar rule.
Show the NHSP you'd write, the Rust it should become, and why it's the only sensible spelling.

By contributing you agree that your work is licensed under MIT OR Apache-2.0, like the rest of the project.
