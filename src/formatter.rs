use std::error::Error;
use std::fmt;

use crate::lexer::{self, Symbol, Token, TokenKind};
use crate::parser::{self, LayoutMark, LayoutRole};
use crate::{Diagnostic, Position};

#[derive(Debug)]
pub enum FormatError {
    Source(Diagnostic),
    Internal,
}

impl fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => error.fmt(formatter),
            Self::Internal => formatter.write_str("internal formatter error"),
        }
    }
}

impl Error for FormatError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Source(error) => Some(error),
            Self::Internal => None,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Word,
    Text,
    Integer,
    Symbol(Symbol),
    Newline,
    EndOfFile,
}

struct SourceToken<'a> {
    kind: Kind,
    position: Position,
    text: &'a str,
}

fn source_tokens(source: &str) -> Result<(Vec<Token>, Vec<SourceToken<'_>>), Diagnostic> {
    let (tokens, spans) = lexer::lex_spanned(source)?;
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let originals = tokens
        .iter()
        .zip(spans)
        .map(|(token, span)| SourceToken {
            kind: match token.kind {
                TokenKind::Word(_) => Kind::Word,
                TokenKind::Text(_) => Kind::Text,
                TokenKind::Integer(_) => Kind::Integer,
                TokenKind::Symbol(symbol) => Kind::Symbol(symbol),
                TokenKind::Newline => Kind::Newline,
                TokenKind::EndOfFile => Kind::EndOfFile,
            },
            position: token.position,
            text: &text[span],
        })
        .collect();
    Ok((tokens, originals))
}

fn spelling<'a>(tokens: &'a [SourceToken<'a>]) -> impl Iterator<Item = (Kind, &'a str)> {
    tokens
        .iter()
        .filter(|token| !matches!(token.kind, Kind::Newline | Kind::EndOfFile))
        .map(|token| (token.kind, token.text))
}

#[derive(Clone, Copy)]
enum Bracket {
    Inline,
    Expanded,
}

impl Bracket {
    fn at(tokens_after_opening: &[SourceToken<'_>]) -> Self {
        let newlines = tokens_after_opening
            .iter()
            .take_while(|token| token.kind == Kind::Newline)
            .count();
        if newlines == 0 || tokens_after_opening.get(newlines).is_some_and(is_closing) {
            Self::Inline
        } else {
            Self::Expanded
        }
    }

    fn indent(self) -> usize {
        match self {
            Self::Inline => 0,
            Self::Expanded => 1,
        }
    }
}

fn is_closing(token: &SourceToken<'_>) -> bool {
    matches!(
        token.kind,
        Kind::Symbol(Symbol::CloseParen | Symbol::CloseBracket)
    )
}

#[derive(Default)]
struct Gap {
    newlines: usize,
    opens_body: bool,
}

struct Previous {
    kind: Kind,
    role: Option<LayoutRole>,
    opening: Option<Bracket>,
    newlines_before_comma: usize,
}

impl Previous {
    fn line_breaks(
        &self,
        gap: &Gap,
        role: Option<LayoutRole>,
        closing: Option<Bracket>,
        enclosing: Option<Bracket>,
    ) -> usize {
        if let Some(bracket) = closing.or(self.opening) {
            return bracket.indent();
        }
        if role == Some(LayoutRole::ItemSeparator) {
            return 0;
        }
        if self.role == Some(LayoutRole::ItemSeparator) {
            return match enclosing {
                Some(Bracket::Expanded) => gap.newlines.max(self.newlines_before_comma).clamp(1, 2),
                Some(Bracket::Inline) | None => 0,
            };
        }
        let limit = if gap.opens_body || role == Some(LayoutRole::CloseBody) {
            1
        } else {
            2
        };
        gap.newlines.min(limit)
    }

    fn needs_space(&self, kind: Kind, role: Option<LayoutRole>) -> bool {
        !matches!(
            self.kind,
            Kind::Symbol(Symbol::OpenParen | Symbol::OpenBracket)
        ) && !matches!(
            kind,
            Kind::Symbol(
                Symbol::CloseParen
                    | Symbol::CloseBracket
                    | Symbol::Comma
                    | Symbol::Colon
                    | Symbol::Period
            )
        ) && self.role != Some(LayoutRole::Negate)
            && role != Some(LayoutRole::CallOpening)
    }
}

fn render(tokens: &[SourceToken<'_>], marks: Vec<LayoutMark>, capacity: usize) -> Option<String> {
    let mut marks = marks.into_iter().peekable();
    let mut output = String::with_capacity(capacity);
    let mut brackets = Vec::new();
    let mut depth = 0usize;
    let mut gap = Gap::default();
    let mut previous: Option<Previous> = None;

    for (index, token) in tokens.iter().enumerate() {
        let role = marks
            .next_if(|mark| mark.position == token.position)
            .map(|mark| mark.role);
        if token.kind == Kind::Newline {
            gap.newlines += 1;
            gap.opens_body |= role == Some(LayoutRole::OpenBody);
            continue;
        }
        if token.kind == Kind::EndOfFile {
            break;
        }
        depth += usize::from(gap.opens_body);
        depth = depth.checked_sub(usize::from(role == Some(LayoutRole::CloseBody)))?;
        let closing = if is_closing(token) {
            let bracket: Bracket = brackets.pop()?;
            depth = depth.checked_sub(bracket.indent())?;
            Some(bracket)
        } else {
            None
        };
        if let Some(previous) = previous {
            let newlines = previous.line_breaks(&gap, role, closing, brackets.last().copied());
            if newlines > 0 {
                output.extend(std::iter::repeat_n('\n', newlines));
                output.extend(std::iter::repeat_n(' ', depth * 4));
            } else if previous.needs_space(token.kind, role) {
                output.push(' ');
            }
        }
        output.push_str(token.text);
        let opening = if matches!(
            token.kind,
            Kind::Symbol(Symbol::OpenParen | Symbol::OpenBracket)
        ) {
            let bracket = Bracket::at(&tokens[index + 1..]);
            brackets.push(bracket);
            depth += bracket.indent();
            Some(bracket)
        } else {
            None
        };
        previous = Some(Previous {
            kind: token.kind,
            role,
            opening,
            newlines_before_comma: gap.newlines,
        });
        gap = Gap::default();
    }

    if depth != 0 || !brackets.is_empty() || marks.next().is_some() {
        return None;
    }
    if !output.is_empty() {
        output.push('\n');
    }
    Some(output)
}

pub fn format_source(source: &str) -> Result<String, FormatError> {
    let (tokens, original) = source_tokens(source).map_err(FormatError::Source)?;
    let marks = parser::parse_with_layout(tokens).map_err(FormatError::Source)?;
    let formatted = render(&original, marks, source.len()).ok_or(FormatError::Internal)?;
    let (tokens, reformatted) = source_tokens(&formatted).map_err(|_| FormatError::Internal)?;
    if !spelling(&original).eq(spelling(&reformatted)) || parser::parse(tokens).is_err() {
        return Err(FormatError::Internal);
    }
    Ok(formatted)
}

#[cfg(test)]
mod tests;
