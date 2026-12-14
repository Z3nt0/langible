use std::collections::VecDeque;

use crate::ast::{
    BinaryOperator, BindingKind, Branch, Expression, ExpressionKind, Function, MAX_NESTING_DEPTH,
    Name, Parameter, Stage, Statement, Type,
};
use crate::lexer::{Symbol, Token, TokenKind};
use crate::{Diagnostic, Position};

const NOT_OPERAND_PRECEDENCE: u8 = 3;
const NEGATE_OPERAND_PRECEDENCE: u8 = 7;

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockKind {
    Function,
    If,
    While,
    For,
    From,
}

impl BlockKind {
    fn from_label(word: &str) -> Option<Self> {
        match word {
            "function" => Some(Self::Function),
            "if" => Some(Self::If),
            "while" => Some(Self::While),
            "for" => Some(Self::For),
            "from" => Some(Self::From),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::If => "if",
            Self::While => "while",
            Self::For => "for",
            Self::From => "from",
        }
    }

    fn article(self) -> &'static str {
        match self {
            Self::If => "an",
            Self::Function | Self::While | Self::For | Self::From => "a",
        }
    }
}

enum BlockEnd {
    End,
    Else,
    ElseIf,
}

struct Parser {
    tokens: VecDeque<Token>,
    last_position: Position,
    in_function: bool,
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

    fn front_word(&self) -> Option<&str> {
        match self.tokens.front().map(|token| &token.kind) {
            Some(TokenKind::Word(word)) => Some(word),
            Some(
                TokenKind::Text(_)
                | TokenKind::Integer(_)
                | TokenKind::Symbol(_)
                | TokenKind::Newline
                | TokenKind::EndOfFile,
            )
            | None => None,
        }
    }

    fn at_symbol(&self, expected: Symbol) -> bool {
        matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Symbol(symbol)) if *symbol == expected)
    }

    fn at_word(&self, expected: &str) -> bool {
        self.front_word() == Some(expected)
    }

    fn at_newline(&self) -> bool {
        matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::Newline)
        )
    }

    fn at_end(&self) -> bool {
        matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::EndOfFile) | None
        )
    }

    fn skip_newlines(&mut self) -> Result<(), Diagnostic> {
        while self.at_newline() {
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
        if !self.at_newline() {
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

    fn type_name(&mut self) -> Result<Type, Diagnostic> {
        let position = self.position();
        let kind = match self.front_word() {
            Some("Integer") => Type::Integer,
            Some("Text") => Type::Text,
            Some("Boolean") => Type::Boolean,
            Some("List") => {
                self.take()?;
                self.require_word("of", "expected 'of' after 'List'; write 'List of Integer'")?;
                self.require_word(
                    "Integer",
                    "expected 'Integer' after 'List of'; other list element types are not supported",
                )?;
                return Ok(Type::IntegerList);
            }
            _ => {
                return Err(Diagnostic::syntax(
                    position,
                    "expected a type: Integer, Text, Boolean, or List of Integer",
                ));
            }
        };
        self.take()?;
        Ok(kind)
    }

    fn close(&mut self, kind: BlockKind, opening: Position) -> Result<(), Diagnostic> {
        let end = self.take()?;
        if let Some(label) = self.front_word().and_then(BlockKind::from_label) {
            self.take()?;
            if label != kind {
                return Err(Diagnostic::syntax(
                    end.position,
                    format!(
                        "this 'end {}' closes {} '{}' opened at {}:{}",
                        label.label(),
                        kind.article(),
                        kind.label(),
                        opening.line,
                        opening.column
                    ),
                ));
            }
        }
        Ok(())
    }

    fn unclosed(&self, kind: BlockKind, opening: Position) -> Diagnostic {
        Diagnostic::syntax(
            self.position(),
            format!(
                "expected 'end' to close '{}' opened at {}:{}",
                kind.label(),
                opening.line,
                opening.column
            ),
        )
    }

    fn is_collection_start(&self) -> bool {
        self.at_word("from")
            && matches!(
                self.tokens.get(1).map(|token| &token.kind),
                Some(TokenKind::Word(_))
            )
            && matches!(self.tokens.get(2).map(|token| &token.kind), Some(TokenKind::Word(word)) if word == "in")
    }

    fn binary_operator(&self) -> Option<(BinaryOperator, u8)> {
        match self.tokens.front().map(|token| &token.kind) {
            Some(TokenKind::Symbol(symbol)) => symbol_operator(*symbol),
            Some(TokenKind::Word(word)) => match word.as_str() {
                "or" => Some((BinaryOperator::Or, 1)),
                "and" => Some((BinaryOperator::And, 2)),
                _ => None,
            },
            Some(TokenKind::Text(_) | TokenKind::Integer(_) | TokenKind::Newline)
            | Some(TokenKind::EndOfFile)
            | None => None,
        }
    }

    fn expression(&mut self, minimum: u8, nesting: usize) -> Result<Expression, Diagnostic> {
        if nesting >= MAX_NESTING_DEPTH {
            return Err(Diagnostic::syntax(
                self.position(),
                "expression nesting exceeds 128 levels",
            ));
        }
        let mut left = self.primary(nesting)?;
        loop {
            self.reject_division_symbol()?;
            let Some((operator, precedence)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum {
                break;
            }
            let position = self.take()?.position;
            let right = self.expression(precedence + 1, nesting + 1)?;
            if matches!(operator, BinaryOperator::Or) {
                require_and_grouping(&left, &right, position)?;
            }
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

    fn reject_division_symbol(&self) -> Result<(), Diagnostic> {
        if self.at_symbol(Symbol::Slash) {
            return Err(Diagnostic::syntax(
                self.position(),
                "'/' on Integer values would drop the fraction; use quotient(a, b) or remainder(a, b)",
            ));
        }
        if self.at_symbol(Symbol::Percent) {
            return Err(Diagnostic::syntax(
                self.position(),
                "'%' is not an operator; use remainder(a, b)",
            ));
        }
        Ok(())
    }

    fn integer_division(
        &mut self,
        name: String,
        position: Position,
        nesting: usize,
    ) -> Result<ExpressionKind, Diagnostic> {
        if !self.at_symbol(Symbol::OpenParen) {
            return Err(Diagnostic::syntax(
                self.position(),
                format!("expected '(' after '{name}'; write '{name}(a, b)'"),
            ));
        }
        self.take()?;
        let arguments = self.arguments(nesting)?;
        let found = arguments.len();
        let [left, right] =
            <[Expression; 2]>::try_from(arguments).map_err(|_| Diagnostic::ArgumentCount {
                position,
                name: name.clone(),
                expected: 2,
                found,
            })?;
        let operator = if name == "quotient" {
            BinaryOperator::Divide
        } else {
            BinaryOperator::Remainder
        };
        Ok(ExpressionKind::Binary {
            left: Box::new(left),
            operator,
            right: Box::new(right),
        })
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
            TokenKind::Word(text) if text == "true" => ExpressionKind::Boolean(true),
            TokenKind::Word(text) if text == "false" => ExpressionKind::Boolean(false),
            TokenKind::Word(text) if text == "not" => {
                let operand = self.expression(NOT_OPERAND_PRECEDENCE, nesting + 1)?;
                if operand.is_ungrouped_comparison() {
                    return Err(Diagnostic::syntax(
                        token.position,
                        "'not' before a comparison needs parentheses; write 'not (...)'",
                    ));
                }
                ExpressionKind::Not(Box::new(operand))
            }
            TokenKind::Word(text) if text == "quotient" || text == "remainder" => {
                self.integer_division(text, token.position, nesting)?
            }
            TokenKind::Word(text) if !is_reserved(&text) => {
                let name = Name {
                    text,
                    position: token.position,
                };
                if self.at_symbol(Symbol::OpenParen) {
                    self.take()?;
                    ExpressionKind::Call {
                        name,
                        arguments: self.arguments(nesting)?,
                    }
                } else {
                    ExpressionKind::Name(name)
                }
            }
            TokenKind::Symbol(Symbol::Minus) => {
                if matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Integer(digits)) if digits.trim_start_matches('0') == "9223372036854775808")
                {
                    self.take()?;
                    ExpressionKind::Integer(i64::MIN)
                } else {
                    ExpressionKind::Negate(Box::new(
                        self.expression(NEGATE_OPERAND_PRECEDENCE, nesting + 1)?,
                    ))
                }
            }
            TokenKind::Symbol(Symbol::OpenParen) => {
                self.skip_newlines()?;
                let value = self.expression(0, nesting + 1)?;
                self.skip_newlines()?;
                self.require_symbol(Symbol::CloseParen, "expected ')' to close expression")?;
                return Ok(value.into_grouped());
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

    fn arguments(&mut self, nesting: usize) -> Result<Vec<Expression>, Diagnostic> {
        let mut arguments = Vec::new();
        self.skip_newlines()?;
        if self.at_symbol(Symbol::CloseParen) {
            self.take()?;
            return Ok(arguments);
        }
        loop {
            arguments.push(self.expression(0, nesting + 1)?);
            self.skip_newlines()?;
            if self.at_symbol(Symbol::CloseParen) {
                self.take()?;
                return Ok(arguments);
            }
            self.require_symbol(Symbol::Comma, "expected ',' or ')' after call argument")?;
            self.skip_newlines()?;
        }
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
        let opening = self.take()?.position;
        let item = self.name()?;
        self.require_word("in", "expected 'in' after collection item name")?;
        let source = self.expression(0, nesting + 1)?;
        if !self.at_newline() {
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
                self.close(BlockKind::From, opening)?;
                break;
            }
            if self.at_end() {
                return Err(self.unclosed(BlockKind::From, opening));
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
            opening,
        )
    }

    fn block(
        &mut self,
        kind: BlockKind,
        opening: Position,
        depth: usize,
        allow_else: bool,
    ) -> Result<(Vec<Statement>, BlockEnd), Diagnostic> {
        if depth > MAX_NESTING_DEPTH {
            return Err(Diagnostic::syntax(
                opening,
                "block nesting exceeds 128 levels",
            ));
        }
        let mut statements = Vec::new();
        loop {
            self.skip_newlines()?;
            if self.at_end() {
                return Err(self.unclosed(kind, opening));
            }
            if self.at_word("end") {
                self.close(kind, opening)?;
                return Ok((statements, BlockEnd::End));
            }
            if allow_else && self.at_word("else") {
                self.take()?;
                if self.at_word("if") {
                    self.take()?;
                    return Ok((statements, BlockEnd::ElseIf));
                }
                self.finish_line("expected a newline after 'else'")?;
                return Ok((statements, BlockEnd::Else));
            }
            statements.push(self.statement(depth)?);
            self.finish_line("expected a newline after the statement")?;
        }
    }

    fn function(&mut self, opening: Position, depth: usize) -> Result<Statement, Diagnostic> {
        if depth > 0 {
            return Err(Diagnostic::syntax(
                opening,
                "functions can only be declared at top level",
            ));
        }
        let name = self.name()?;
        self.require_symbol(Symbol::OpenParen, "expected '(' after the function name")?;
        let mut parameters = Vec::new();
        if !self.at_symbol(Symbol::CloseParen) {
            loop {
                let name = self.name()?;
                self.require_symbol(
                    Symbol::Colon,
                    "expected ':' and a type after parameter name",
                )?;
                parameters.push(Parameter {
                    name,
                    kind: self.type_name()?,
                });
                if !self.at_symbol(Symbol::Comma) {
                    break;
                }
                self.take()?;
            }
        }
        self.require_symbol(Symbol::CloseParen, "expected ',' or ')' after parameter")?;
        self.require_word(
            "returns",
            "expected 'returns' and a result type after the parameters",
        )?;
        let result = self.type_name()?;
        self.finish_line("expected a newline after the function result type")?;
        self.in_function = true;
        let body = self.block(BlockKind::Function, opening, depth + 1, false);
        self.in_function = false;
        let (body, _) = body?;
        Ok(Statement::Function(Function {
            name,
            parameters,
            result,
            body,
        }))
    }

    fn if_statement(&mut self, opening: Position, depth: usize) -> Result<Statement, Diagnostic> {
        let mut branches = Vec::new();
        let mut condition = self.expression(0, depth)?;
        self.finish_line("expected a newline after the 'if' condition")?;
        loop {
            let (body, ending) = self.block(BlockKind::If, opening, depth + 1, true)?;
            branches.push(Branch { condition, body });
            match ending {
                BlockEnd::End => {
                    return Ok(Statement::If {
                        branches,
                        else_body: None,
                    });
                }
                BlockEnd::Else => {
                    let (else_body, _) = self.block(BlockKind::If, opening, depth + 1, false)?;
                    return Ok(Statement::If {
                        branches,
                        else_body: Some(else_body),
                    });
                }
                BlockEnd::ElseIf => {
                    condition = self.expression(0, depth)?;
                    self.finish_line("expected a newline after the 'else if' condition")?;
                }
            }
        }
    }

    fn while_statement(
        &mut self,
        opening: Position,
        depth: usize,
    ) -> Result<Statement, Diagnostic> {
        let condition = self.expression(0, depth)?;
        self.finish_line("expected a newline after the 'while' condition")?;
        let (body, _) = self.block(BlockKind::While, opening, depth + 1, false)?;
        Ok(Statement::While { condition, body })
    }

    fn for_statement(&mut self, opening: Position, depth: usize) -> Result<Statement, Diagnostic> {
        self.require_word("each", "expected 'each' after 'for'")?;
        let item = self.name()?;
        self.require_word("in", "expected 'in' after the loop item name")?;
        let source = self.expression(0, depth)?;
        self.finish_line("expected a newline after the loop source")?;
        let (body, _) = self.block(BlockKind::For, opening, depth + 1, false)?;
        Ok(Statement::ForEach { item, source, body })
    }

    fn statement(&mut self, depth: usize) -> Result<Statement, Diagnostic> {
        let token = self.take()?;
        let word = match token.kind {
            TokenKind::Word(word) => word,
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => {
                return Err(Diagnostic::syntax(
                    token.position,
                    "expected a declaration, update, 'show', or block statement",
                ));
            }
        };
        match word.as_str() {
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
                    value: self.expression(0, depth)?,
                })
            }
            "set" => {
                let name = self.name()?;
                self.require_word("to", "expected 'to' after update target")?;
                Ok(Statement::Set {
                    name,
                    value: self.expression(0, depth)?,
                })
            }
            "show" if self.in_function => Err(Diagnostic::syntax(
                token.position,
                "show is not allowed inside a function; return the value and show it at top level",
            )),
            "show" => Ok(Statement::Show(self.expression(0, depth)?)),
            "return" if !self.in_function => Err(Diagnostic::syntax(
                token.position,
                "return is only allowed inside a function",
            )),
            "return" => Ok(Statement::Return(self.expression(0, depth)?)),
            "if" => self.if_statement(token.position, depth),
            "while" => self.while_statement(token.position, depth),
            "for" => self.for_statement(token.position, depth),
            "function" => self.function(token.position, depth),
            "end" => Err(Diagnostic::syntax(
                token.position,
                "unexpected 'end'; no block is open",
            )),
            "else" => Err(Diagnostic::syntax(
                token.position,
                "unexpected 'else'; it must follow an 'if' block that has no 'else' yet",
            )),
            _ => Err(Diagnostic::syntax(
                token.position,
                "expected 'let', 'var', 'set', 'show', 'if', 'while', 'for each', 'return', or 'function'; use 'set' to update an existing binding",
            )),
        }
    }
}

fn is_reserved(word: &str) -> bool {
    matches!(
        word,
        "let"
            | "var"
            | "set"
            | "to"
            | "show"
            | "end"
            | "true"
            | "false"
            | "not"
            | "and"
            | "or"
            | "quotient"
            | "remainder"
    )
}

fn require_and_grouping(
    left: &Expression,
    right: &Expression,
    position: Position,
) -> Result<(), Diagnostic> {
    let reading = if left.is_ungrouped_and() {
        "(... and ...) or ..."
    } else if right.is_ungrouped_and() {
        "... or (... and ...)"
    } else {
        return Ok(());
    };
    Err(Diagnostic::syntax(
        position,
        format!("mixing 'and' and 'or' needs parentheses; this reads as '{reading}'"),
    ))
}

fn symbol_operator(symbol: Symbol) -> Option<(BinaryOperator, u8)> {
    match symbol {
        Symbol::EqualEqual => Some((BinaryOperator::Equal, 4)),
        Symbol::NotEqual => Some((BinaryOperator::NotEqual, 4)),
        Symbol::Less => Some((BinaryOperator::Less, 4)),
        Symbol::LessEqual => Some((BinaryOperator::LessEqual, 4)),
        Symbol::Greater => Some((BinaryOperator::Greater, 4)),
        Symbol::GreaterEqual => Some((BinaryOperator::GreaterEqual, 4)),
        Symbol::Plus => Some((BinaryOperator::Add, 5)),
        Symbol::Minus => Some((BinaryOperator::Subtract, 5)),
        Symbol::Star => Some((BinaryOperator::Multiply, 6)),
        Symbol::Slash
        | Symbol::Percent
        | Symbol::Equals
        | Symbol::OpenParen
        | Symbol::CloseParen
        | Symbol::OpenBracket
        | Symbol::CloseBracket
        | Symbol::Comma
        | Symbol::Colon => None,
    }
}

pub(crate) fn parse(tokens: Vec<Token>) -> Result<Vec<Statement>, Diagnostic> {
    let mut parser = Parser {
        tokens: tokens.into(),
        last_position: Position { line: 1, column: 1 },
        in_function: false,
    };
    let mut statements = Vec::new();
    loop {
        parser.skip_newlines()?;
        if parser.at_end() {
            return Ok(statements);
        }
        statements.push(parser.statement(0)?);
        parser.finish_line("expected a newline after the statement")?;
    }
}
