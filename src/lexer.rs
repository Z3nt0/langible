use std::iter::Peekable;
use std::ops::Range;
use std::str::CharIndices;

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
    characters: Peekable<CharIndices<'a>>,
    position: Position,
}

impl Lexer<'_> {
    fn peek(&mut self) -> Option<char> {
        self.characters.peek().map(|&(_, character)| character)
    }

    fn advance(&mut self) -> Option<char> {
        let (_, character) = self.characters.next()?;
        if character == '\n' {
            self.position.line += 1;
            self.position.column = 1;
        } else {
            self.position.column += 1;
        }
        Some(character)
    }

    fn followed_by_equals(&mut self, single: Symbol, double: Symbol) -> Symbol {
        if self.peek() == Some('=') {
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
    let (tokens, error) = lex_until_error(source);
    error.map_or(Ok(tokens), Err)
}

pub(crate) fn lex_until_error(source: &str) -> (Vec<Token>, Option<Diagnostic>) {
    let mut tokens = Vec::new();
    let error = lex_tokens(source, &mut tokens, |_| {}).err();
    (tokens, error)
}

pub(crate) fn lex_spanned(source: &str) -> Result<(Vec<Token>, Vec<Range<usize>>), Diagnostic> {
    let mut tokens = Vec::new();
    let mut spans = Vec::new();
    lex_tokens(source, &mut tokens, |span| spans.push(span))?;
    Ok((tokens, spans))
}

fn lex_tokens(
    source: &str,
    tokens: &mut Vec<Token>,
    mut record_span: impl FnMut(Range<usize>),
) -> Result<(), Diagnostic> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lexer = Lexer {
        characters: source.char_indices().peekable(),
        position: Position { line: 1, column: 1 },
    };
    while let Some((start, character)) = lexer.characters.peek().copied() {
        let position = lexer.position;
        lexer.advance();
        let kind = match character {
            ' ' | '\t' => continue,
            '\n' => TokenKind::Newline,
            '\r' => {
                if lexer.peek() != Some('\n') {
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
                if lexer.peek() != Some('=') {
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
            '.' if lexer.peek().is_some_and(|next| next.is_ascii_digit()) => {
                return Err(Diagnostic::syntax(
                    position,
                    "fractional numbers are not supported in this milestone",
                ));
            }
            '.' => TokenKind::Symbol(Symbol::Period),
            '"' => TokenKind::Text(lexer.text(position)?),
            character if character.is_ascii_digit() => {
                let mut digits = String::from(character);
                while let Some(next) = lexer.peek() {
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
                while let Some(next) = lexer.peek() {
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
        let end = lexer
            .characters
            .peek()
            .map_or(source.len(), |&(end, _)| end);
        record_span(start..end);
    }
    tokens.push(Token {
        kind: TokenKind::EndOfFile,
        position: lexer.position,
    });
    record_span(source.len()..source.len());
    Ok(())
}
