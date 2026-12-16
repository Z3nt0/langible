use std::iter::Peekable;
use std::str::Chars;

use crate::{Diagnostic, Position};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Symbol {
    Equals,
    EqualEqual,
    NotEqual,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    OpenParen,
    CloseParen,
    OpenBracket,
    CloseBracket,
    Comma,
    Colon,
    Period,
}

pub(crate) enum TokenKind {
    Word(String),
    Text(String),
    Integer(String),
    Symbol(Symbol),
    Newline,
    EndOfFile,
}

pub(crate) struct Token {
    pub kind: TokenKind,
    pub position: Position,
}

struct Lexer<'a> {
    characters: Peekable<Chars<'a>>,
    position: Position,
}

impl Lexer<'_> {
    fn advance(&mut self) -> Option<char> {
        let character = self.characters.next()?;
        if character == '\n' {
            self.position.line += 1;
            self.position.column = 1;
        } else {
            self.position.column += 1;
        }
        Some(character)
    }

    fn followed_by_equals(&mut self, single: Symbol, double: Symbol) -> Symbol {
        if self.characters.peek() == Some(&'=') {
            self.advance();
            double
        } else {
            single
        }
    }

    fn text(&mut self, start: Position) -> Result<String, Diagnostic> {
        let mut value = String::new();
        loop {
            let position = self.position;
            match self.advance() {
                Some('"') => return Ok(value),
                Some('\n' | '\r') => {
                    return Err(Diagnostic::syntax(
                        position,
                        "line break in text literal; use '\\n'",
                    ));
                }
                Some('\\') => {
                    let escaped = match self.advance() {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some(_) => return Err(Diagnostic::syntax(position, "unknown text escape")),
                        None => return Err(Diagnostic::syntax(start, "unterminated text literal")),
                    };
                    value.push(escaped);
                }
                Some(character) if character.is_control() => {
                    return Err(Diagnostic::syntax(
                        position,
                        "control character in text literal; use an escape",
                    ));
                }
                Some(character) => value.push(character),
                None => return Err(Diagnostic::syntax(start, "unterminated text literal")),
            }
        }
    }
}

pub(crate) fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut lexer = Lexer {
        characters: source
            .strip_prefix('\u{feff}')
            .unwrap_or(source)
            .chars()
            .peekable(),
        position: Position { line: 1, column: 1 },
    };
    let mut tokens = Vec::new();
    while let Some(character) = lexer.characters.peek().copied() {
        let position = lexer.position;
        lexer.advance();
        let kind = match character {
            ' ' | '\t' => continue,
            '\n' => TokenKind::Newline,
            '\r' => {
                if lexer.characters.peek() != Some(&'\n') {
                    return Err(Diagnostic::syntax(
                        position,
                        "expected LF after carriage return",
                    ));
                }
                lexer.advance();
                TokenKind::Newline
            }
            '=' => TokenKind::Symbol(lexer.followed_by_equals(Symbol::Equals, Symbol::EqualEqual)),
            '!' => {
                if lexer.characters.peek() != Some(&'=') {
                    return Err(Diagnostic::syntax(position, "expected '=' after '!'"));
                }
                lexer.advance();
                TokenKind::Symbol(Symbol::NotEqual)
            }
            '<' => TokenKind::Symbol(lexer.followed_by_equals(Symbol::Less, Symbol::LessEqual)),
            '>' => {
                TokenKind::Symbol(lexer.followed_by_equals(Symbol::Greater, Symbol::GreaterEqual))
            }
            '+' => TokenKind::Symbol(Symbol::Plus),
            '-' => TokenKind::Symbol(Symbol::Minus),
            '*' => TokenKind::Symbol(Symbol::Star),
            '/' => TokenKind::Symbol(Symbol::Slash),
            '%' => TokenKind::Symbol(Symbol::Percent),
            '(' => TokenKind::Symbol(Symbol::OpenParen),
            ')' => TokenKind::Symbol(Symbol::CloseParen),
            '[' => TokenKind::Symbol(Symbol::OpenBracket),
            ']' => TokenKind::Symbol(Symbol::CloseBracket),
            ',' => TokenKind::Symbol(Symbol::Comma),
            ':' => TokenKind::Symbol(Symbol::Colon),
            '.' if lexer.characters.peek().is_some_and(char::is_ascii_digit) => {
                return Err(Diagnostic::syntax(
                    position,
                    "fractional numbers are not supported in this milestone",
                ));
            }
            '.' => TokenKind::Symbol(Symbol::Period),
            '"' => TokenKind::Text(lexer.text(position)?),
            character if character.is_ascii_digit() => {
                let mut digits = String::from(character);
                while let Some(next) = lexer.characters.peek().copied() {
                    if !next.is_ascii_digit() {
                        break;
                    }
                    digits.push(next);
                    lexer.advance();
                }
                TokenKind::Integer(digits)
            }
            character if character.is_ascii_alphabetic() || character == '_' => {
                let mut name = String::from(character);
                while let Some(next) = lexer.characters.peek().copied() {
                    if !next.is_ascii_alphanumeric() && next != '_' {
                        break;
                    }
                    name.push(next);
                    lexer.advance();
                }
                TokenKind::Word(name)
            }
            character => {
                return Err(Diagnostic::syntax(
                    position,
                    format!("unsupported character {character:?}"),
                ));
            }
        };
        tokens.push(Token { kind, position });
    }
    tokens.push(Token {
        kind: TokenKind::EndOfFile,
        position: lexer.position,
    });
    Ok(tokens)
}
