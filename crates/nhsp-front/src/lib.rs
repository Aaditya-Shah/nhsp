//! Front end of the Nex Hunter Sky Portal (NHSP) language: lexer, parser and
//! checker. It knows nothing about Rust, so a different back end (for example
//! a direct machine-code compiler) can reuse it unchanged.

pub mod ast;
pub mod check;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod types;

pub use check::{Info, check};
pub use diag::Diag;
pub use parser::parse;

/// Parse and check source text in one step.
pub fn compile_front(src: &str) -> Result<(ast::Program, Info), Vec<Diag>> {
    let program = parse(src).map_err(|d| vec![d])?;
    let info = check(&program)?;
    Ok((program, info))
}
