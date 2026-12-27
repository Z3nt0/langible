mod ast;
mod cache;
mod cleanup;
mod codegen;
mod diagnostic;
pub mod driver;
mod formatter;
mod lexer;
mod parser;
mod prelude;
mod validate;

pub use diagnostic::{Diagnostic, Position};
pub use formatter::{FormatError, format_source};

pub struct CompiledProgram {
    rust_source: String,
}

impl CompiledProgram {
    pub fn rust_source(&self) -> &str {
        &self.rust_source
    }
}

pub fn compile(source: &str) -> Result<CompiledProgram, Diagnostic> {
    let tokens = lexer::lex(source)?;
    let program = validate::validate(parser::parse(tokens)?)?;
    Ok(CompiledProgram {
        rust_source: codegen::generate(&program),
    })
}
