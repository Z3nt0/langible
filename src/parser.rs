use std::iter::Peekable;
use std::vec::IntoIter;

use crate::ast::{BindingKind, Expression, Name, Statement};
use crate::lexer::{Token, TokenKind};
use crate::{Diagnostic, Position};

struct Parser {
    tokens: Peekable<IntoIter<Token>>,
    last_position: Position,
}

impl Parser {
    fn take(&mut self) -> Result<Token, Diagnostic> {
        let token = self
            .tokens
            .next()
            .ok_or_else(|| Diagnostic::syntax(self.last_position, "unexpected end of source"))?;
        self.last_position = token.position;
        Ok(token)
    }

    fn name(&mut self) -> Result<Name, Diagnostic> {
        let token = self.take()?;
        match token.kind {
            TokenKind::Word(text) if is_reserved(&text) => Err(Diagnostic::syntax(
                token.position,
                format!("'{text}' is a reserved word and cannot name a binding"),
            )),
            TokenKind::Word(text) => Ok(Name {
                text,
                position: token.position,
            }),
            TokenKind::Text(_) | TokenKind::Equals | TokenKind::Newline | TokenKind::EndOfFile => {
                Err(Diagnostic::syntax(
                    token.position,
                    "expected a binding name",
                ))
            }
        }
    }

    fn expression(&mut self) -> Result<Expression, Diagnostic> {
        let token = self.take()?;
        match token.kind {
            TokenKind::Text(value) => Ok(Expression::Text(value)),
            TokenKind::Word(text) if !is_reserved(&text) => Ok(Expression::Name(Name {
                text,
                position: token.position,
            })),
            TokenKind::Word(_) | TokenKind::Equals | TokenKind::Newline | TokenKind::EndOfFile => {
                Err(Diagnostic::syntax(
                    token.position,
                    "expected a text literal or name",
                ))
            }
        }
    }

    fn statement(&mut self) -> Result<Statement, Diagnostic> {
        let token = self.take()?;
        match token.kind {
            TokenKind::Word(word) => match word.as_str() {
                "let" | "var" => {
                    let kind = if word == "let" {
                        BindingKind::Fixed
                    } else {
                        BindingKind::Variable
                    };
                    let name = self.name()?;
                    let equals = self.take()?;
                    if !matches!(equals.kind, TokenKind::Equals) {
                        return Err(Diagnostic::syntax(
                            equals.position,
                            "expected '=' after binding name",
                        ));
                    }
                    Ok(Statement::Declare {
                        kind,
                        name,
                        value: self.expression()?,
                    })
                }
                "set" => {
                    let name = self.name()?;
                    let to = self.take()?;
                    if !matches!(&to.kind, TokenKind::Word(word) if word == "to") {
                        return Err(Diagnostic::syntax(
                            to.position,
                            "expected 'to' after update target",
                        ));
                    }
                    Ok(Statement::Set {
                        name,
                        value: self.expression()?,
                    })
                }
                "show" => Ok(Statement::Show(self.expression()?)),
                "end" => Err(Diagnostic::syntax(
                    token.position,
                    "unexpected 'end'; blocks are not implemented in this milestone",
                )),
                _ => Err(Diagnostic::syntax(
                    token.position,
                    "expected 'let', 'var', 'set', or 'show'; use 'set' to update an existing binding",
                )),
            },
            TokenKind::Text(_) | TokenKind::Equals | TokenKind::Newline | TokenKind::EndOfFile => {
                Err(Diagnostic::syntax(
                    token.position,
                    "expected a declaration, update, or 'show' statement",
                ))
            }
        }
    }
}

fn is_reserved(word: &str) -> bool {
    matches!(word, "let" | "var" | "set" | "to" | "show" | "end")
}

pub(crate) fn parse(tokens: Vec<Token>) -> Result<Vec<Statement>, Diagnostic> {
    let mut parser = Parser {
        tokens: tokens.into_iter().peekable(),
        last_position: Position { line: 1, column: 1 },
    };
    let mut statements = Vec::new();
    loop {
        match parser.tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::EndOfFile) | None => return Ok(statements),
            Some(TokenKind::Newline) => {
                parser.take()?;
            }
            Some(TokenKind::Word(_) | TokenKind::Text(_) | TokenKind::Equals) => {
                statements.push(parser.statement()?);
                let boundary = parser.take()?;
                match boundary.kind {
                    TokenKind::Newline => {}
                    TokenKind::EndOfFile => return Ok(statements),
                    TokenKind::Word(_) | TokenKind::Text(_) | TokenKind::Equals => {
                        return Err(Diagnostic::syntax(
                            boundary.position,
                            "expected a newline after the statement",
                        ));
                    }
                }
            }
        }
    }
}
