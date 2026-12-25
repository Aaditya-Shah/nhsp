# Security

## What NHSP protects

- Generated Rust is compiled with `#![forbid(unsafe_code)]`, so NHSP code can't cause memory-safety bugs.
  The one exception is `use c library`, which needs `allow c` and is fenced into its own module.
- Programs can't read or write files, use the network, run other programs or read environment variables
  unless they say `allow files`, `allow network`, `allow run` or `allow environment`.
- Missing values, list positions outside a list, whole-number overflow and division by zero stop the program
  with a clear message instead of producing wrong results.

## What it doesn't

- Permissions apply to NHSP's built-in actions. A Rust crate, C library or Python module you add can do
  anything its own code does. The compiler lists this outside code on every build so it's never hidden.
- The checker finds many mistakes, but it can't prove a program does what you meant.

## Reporting a vulnerability

Please don't open a public issue. Use GitHub's private "Report a vulnerability" button on this repository
(Security tab), or contact the maintainer through <https://github.com/Aaditya-Shah>. You'll get a reply
within a week.
