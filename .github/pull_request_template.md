## What changes for someone writing NHSP

Before:

After:

## How

## Checklist
- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] Tests added for the change (and `examples/expected/` updated if output changed)
- [ ] New error messages say what's wrong and give a `fix:` hint
- [ ] The grammar still has one spelling per idea (no new synonyms)
