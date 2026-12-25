# Roadmap

## 0.1 (now)
- The language, compiler to Rust, friendly errors, permissions
- Tests, the built-in UI kit, Rust crates, C libraries (numbers), Python bridge
- `nhsp run / build / check / test / rust / new / repl`

## 0.2
- Package registry: `use package "name"` for libraries written in NHSP, with the same permission rules
- Plugins for new statements, reviewed and versioned like packages (this is how the language grows with its
  community, rather than changing itself)
- Faster Python bridge that keeps Python running between calls
- C functions that take and give Text
- VS Code extension: highlighting, errors as you type
- `nhsp fmt` to format code

## 0.3
- Android and iOS apps from the same UI code
- Web apps (WebAssembly in the browser) and an online playground
- Running things at the same time (`together` blocks)

## Later
- A compiler that goes straight to machine code (LLVM or Cranelift), so Rust is no longer needed to build.
  The front end (`nhsp-front`) is already separate from the Rust back end to make this possible without
  changing anyone's programs.
- An optional `nhsp ai` helper that explains errors and suggests code, using the user's own AI provider.
