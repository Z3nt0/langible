use std::iter::Peekable;
use std::str::Chars;

use crate::{Diagnostic, Position};

pub(crate) enum TokenKind {
    Word(String),
    Text(String),
    Equals,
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
            '=' => TokenKind::Equals,
            '"' => TokenKind::Text(lexer.text(position)?),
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
                    format!(
                        "unsupported character {character:?}; only text expressions are supported in this milestone"
                    ),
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
