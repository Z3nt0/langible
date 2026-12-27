use std::fmt::Write;
use std::path::Path;

use langible::Diagnostic;

pub const SUCCESS: &str = "{\"version\":1,\"diagnostics\":[]}\n";

fn write_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str(r#"\""#),
            '\\' => output.push_str(r"\\"),
            '\n' => output.push_str(r"\n"),
            '\r' => output.push_str(r"\r"),
            '\t' => output.push_str(r"\t"),
            '\u{0008}' => output.push_str(r"\b"),
            '\u{000c}' => output.push_str(r"\f"),
            '\u{0000}'..='\u{001f}' => {
                write!(output, "\\u{:04x}", u32::from(character)).expect("write to string");
            }
            _ => output.push(character),
        }
    }
    output.push('"');
}

fn write_fix(output: &mut String, source: &str, error: &Diagnostic) {
    let Diagnostic::RetiredComparison { position, negated } = error else {
        output.push_str("null");
        return;
    };
    let line = source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .lines()
        .nth(position.line - 1)
        .unwrap_or_default();
    let mut characters = line.chars();
    let before = position
        .column
        .checked_sub(2)
        .and_then(|index| characters.nth(index));
    let after = characters.nth(2);
    let word = if *negated { "is not" } else { "is" };
    let padding = |character: Option<char>| {
        if character.is_some_and(|character| !character.is_whitespace()) {
            " "
        } else {
            ""
        }
    };
    write!(
        output,
        r#"{{"line":{},"column":{},"endLine":{},"endColumn":{},"replacement":"{}{}{}"}}"#,
        position.line,
        position.column,
        position.line,
        position.column + 2,
        padding(before),
        word,
        padding(after),
    )
    .expect("write to string");
}

pub fn render(path: &Path, source: &str, error: &Diagnostic) -> String {
    let mut output = String::from(r#"{"version":1,"diagnostics":[{"file":"#);
    write_string(&mut output, &path.to_string_lossy());
    let position = error.position();
    write!(
        output,
        r#","line":{},"column":{},"severity":"error","message":"#,
        position.line, position.column,
    )
    .expect("write to string");
    write_string(&mut output, &error.to_string());
    output.push_str(r#","fix":"#);
    write_fix(&mut output, source, error);
    output.push_str("}]}\n");
    output
}
