use std::collections::VecDeque;

use crate::ast::{
    BinaryOperator, BindingKind, Expression, ExpressionKind, MAX_EXPRESSION_DEPTH, Name, Stage,
    Statement,
};
use crate::lexer::{Symbol, Token, TokenKind};
use crate::{Diagnostic, Position};

struct Parser {
    tokens: VecDeque<Token>,
    last_position: Position,
}

impl Parser {
    fn position(&self) -> Position {
        self.tokens
            .front()
            .map(|token| token.position)
            .unwrap_or(self.last_position)
    }

    fn take(&mut self) -> Result<Token, Diagnostic> {
        let token = self
            .tokens
            .pop_front()
            .ok_or_else(|| Diagnostic::syntax(self.last_position, "unexpected end of source"))?;
        self.last_position = token.position;
        Ok(token)
    }

    fn at_symbol(&self, expected: Symbol) -> bool {
        matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Symbol(symbol)) if *symbol == expected)
    }

    fn at_word(&self, expected: &str) -> bool {
        matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Word(word)) if word == expected)
    }

    fn at_end(&self) -> bool {
        matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::EndOfFile) | None
        )
    }

    fn skip_newlines(&mut self) -> Result<(), Diagnostic> {
        while matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::Newline)
        ) {
            self.take()?;
        }
        Ok(())
    }

    fn require_symbol(&mut self, expected: Symbol, message: &str) -> Result<(), Diagnostic> {
        if !self.at_symbol(expected) {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
    }

    fn require_word(&mut self, expected: &str, message: &str) -> Result<(), Diagnostic> {
        if !self.at_word(expected) {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
    }

    fn finish_line(&mut self, message: &str) -> Result<(), Diagnostic> {
        if self.at_end() {
            return Ok(());
        }
        if !matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::Newline)
        ) {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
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
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => Err(Diagnostic::syntax(
                token.position,
                "expected a binding name",
            )),
        }
    }

    fn is_collection_start(&self) -> bool {
        self.at_word("from")
            && matches!(
                self.tokens.get(1).map(|token| &token.kind),
                Some(TokenKind::Word(_))
            )
            && matches!(self.tokens.get(2).map(|token| &token.kind), Some(TokenKind::Word(word)) if word == "in")
    }

    fn expression(&mut self, minimum: u8, nesting: usize) -> Result<Expression, Diagnostic> {
        if nesting >= MAX_EXPRESSION_DEPTH {
            return Err(Diagnostic::syntax(
                self.position(),
                "expression nesting exceeds 128 levels",
            ));
        }
        let mut left = self.primary(nesting)?;
        while let Some(Token {
            kind: TokenKind::Symbol(symbol),
            position,
        }) = self.tokens.front()
        {
            let Some((operator, precedence)) = binary_operator(*symbol) else {
                break;
            };
            if precedence < minimum {
                break;
            }
            let position = *position;
            self.take()?;
            let right = self.expression(precedence + 1, nesting + 1)?;
            left = Expression::new(
                ExpressionKind::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
                position,
            )?;
        }
        Ok(left)
    }

    fn primary(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        if self.is_collection_start() {
            return self.collection(nesting);
        }
        let token = self.take()?;
        let kind = match token.kind {
            TokenKind::Text(text) => ExpressionKind::Text(text),
            TokenKind::Integer(digits) => {
                let value = digits.parse::<i64>().map_err(|_| {
                    Diagnostic::syntax(
                        token.position,
                        "integer literal is outside the signed 64-bit range",
                    )
                })?;
                ExpressionKind::Integer(value)
            }
            TokenKind::Word(text) if !is_reserved(&text) => ExpressionKind::Name(Name {
                text,
                position: token.position,
            }),
            TokenKind::Symbol(Symbol::Minus) => {
                if matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Integer(digits)) if digits.trim_start_matches('0') == "9223372036854775808")
                {
                    self.take()?;
                    ExpressionKind::Integer(i64::MIN)
                } else {
                    ExpressionKind::Negate(Box::new(self.expression(4, nesting + 1)?))
                }
            }
            TokenKind::Symbol(Symbol::OpenParen) => {
                self.skip_newlines()?;
                let value = self.expression(0, nesting + 1)?;
                self.skip_newlines()?;
                self.require_symbol(Symbol::CloseParen, "expected ')' to close expression")?;
                return Ok(value);
            }
            TokenKind::Symbol(Symbol::OpenBracket) => return self.list(token.position, nesting),
            TokenKind::Word(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => {
                return Err(Diagnostic::syntax(
                    token.position,
                    "expected a text literal or name, or a numeric/list expression",
                ));
            }
        };
        Expression::new(kind, token.position)
    }

    fn list(&mut self, position: Position, nesting: usize) -> Result<Expression, Diagnostic> {
        let mut items = Vec::new();
        self.skip_newlines()?;
        if self.at_symbol(Symbol::CloseBracket) {
            self.take()?;
            return Expression::new(ExpressionKind::List(items), position);
        }
        loop {
            items.push(self.expression(0, nesting + 1)?);
            self.skip_newlines()?;
            if self.at_symbol(Symbol::CloseBracket) {
                self.take()?;
                break;
            }
            if self.at_end() {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected ']' to close list",
                ));
            }
            self.require_symbol(Symbol::Comma, "expected ',' or ']' after list item")?;
            self.skip_newlines()?;
            if self.at_symbol(Symbol::CloseBracket) {
                self.take()?;
                break;
            }
        }
        Expression::new(ExpressionKind::List(items), position)
    }

    fn collection(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let opening = self.take()?;
        let item = self.name()?;
        self.require_word("in", "expected 'in' after collection item name")?;
        let source = self.expression(0, nesting + 1)?;
        if !matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::Newline)
        ) {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a newline after collection source",
            ));
        }
        self.take()?;
        let mut stages = Vec::new();
        loop {
            self.skip_newlines()?;
            if self.at_word("end") {
                self.take()?;
                break;
            }
            if self.at_end() {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected 'end' to close collection",
                ));
            }
            let token = self.take()?;
            let stage = match token.kind {
                TokenKind::Word(word) => match word.as_str() {
                    "keep" => {
                        self.require_word("where", "expected 'where' after 'keep'")?;
                        Stage::Keep(self.expression(0, nesting + 1)?)
                    }
                    "transform" => {
                        self.require_word("each", "expected 'each' after 'transform'")?;
                        Stage::Transform(self.expression(0, nesting + 1)?)
                    }
                    "take" => Stage::Take {
                        count: self.expression(0, nesting + 1)?,
                        position: token.position,
                    },
                    "sort" => {
                        self.require_word("ascending", "expected 'ascending' after 'sort'")?;
                        Stage::Sort
                    }
                    _ => {
                        return Err(Diagnostic::syntax(
                            token.position,
                            "expected a collection stage or 'end'",
                        ));
                    }
                },
                TokenKind::Text(_)
                | TokenKind::Integer(_)
                | TokenKind::Symbol(_)
                | TokenKind::Newline
                | TokenKind::EndOfFile => {
                    return Err(Diagnostic::syntax(
                        token.position,
                        "expected a collection stage or 'end'",
                    ));
                }
            };
            stages.push(stage);
            self.finish_line("expected a newline after collection stage")?;
        }
        Expression::new(
            ExpressionKind::Collection {
                item,
                source: Box::new(source),
                stages,
            },
            opening.position,
        )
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
                    self.require_symbol(Symbol::Equals, "expected '=' after binding name")?;
                    Ok(Statement::Declare {
                        kind,
                        name,
                        value: self.expression(0, 0)?,
                    })
                }
                "set" => {
                    let name = self.name()?;
                    self.require_word("to", "expected 'to' after update target")?;
                    Ok(Statement::Set {
                        name,
                        value: self.expression(0, 0)?,
                    })
                }
                "show" => Ok(Statement::Show(self.expression(0, 0)?)),
                "end" => Err(Diagnostic::syntax(
                    token.position,
                    "unexpected 'end'; no collection block is open",
                )),
                _ => Err(Diagnostic::syntax(
                    token.position,
                    "expected 'let', 'var', 'set', or 'show'; use 'set' to update an existing binding",
                )),
            },
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => Err(Diagnostic::syntax(
                token.position,
                "expected a declaration, update, or 'show' statement",
            )),
        }
    }
}

fn is_reserved(word: &str) -> bool {
    matches!(word, "let" | "var" | "set" | "to" | "show" | "end")
}

fn binary_operator(symbol: Symbol) -> Option<(BinaryOperator, u8)> {
    match symbol {
        Symbol::EqualEqual => Some((BinaryOperator::Equal, 1)),
        Symbol::NotEqual => Some((BinaryOperator::NotEqual, 1)),
        Symbol::Less => Some((BinaryOperator::Less, 1)),
        Symbol::LessEqual => Some((BinaryOperator::LessEqual, 1)),
        Symbol::Greater => Some((BinaryOperator::Greater, 1)),
        Symbol::GreaterEqual => Some((BinaryOperator::GreaterEqual, 1)),
        Symbol::Plus => Some((BinaryOperator::Add, 2)),
        Symbol::Minus => Some((BinaryOperator::Subtract, 2)),
        Symbol::Star => Some((BinaryOperator::Multiply, 3)),
        Symbol::Slash => Some((BinaryOperator::Divide, 3)),
        Symbol::Percent => Some((BinaryOperator::Remainder, 3)),
        Symbol::Equals
        | Symbol::OpenParen
        | Symbol::CloseParen
        | Symbol::OpenBracket
        | Symbol::CloseBracket
        | Symbol::Comma => None,
    }
}

pub(crate) fn parse(tokens: Vec<Token>) -> Result<Vec<Statement>, Diagnostic> {
    let mut parser = Parser {
        tokens: tokens.into(),
        last_position: Position { line: 1, column: 1 },
    };
    let mut statements = Vec::new();
    loop {
        parser.skip_newlines()?;
        if parser.at_end() {
            return Ok(statements);
        }
        statements.push(parser.statement()?);
        parser.finish_line("expected a newline after the statement")?;
    }
}
