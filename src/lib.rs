mod ast;
mod codegen;
mod diagnostic;
pub mod driver;
mod lexer;
mod parser;
mod validate;

pub use diagnostic::{Diagnostic, Position};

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
    let statements = parser::parse(tokens)?;
    let validated = validate::validate(statements)?;
    Ok(CompiledProgram {
        rust_source: codegen::generate(&validated),
    })
}
