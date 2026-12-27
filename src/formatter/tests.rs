use std::fs;
use std::path::Path;

use crate::{Position, codegen, lexer, parser, validate};

use super::format_source;

fn compile_with_fixed_positions(source: &str) -> Result<String, String> {
    let mut tokens = lexer::lex(source).map_err(|error| error.to_string())?;
    for token in &mut tokens {
        token.position = Position { line: 1, column: 1 };
    }
    let statements = parser::parse(tokens).map_err(|error| error.to_string())?;
    let program = validate::validate(statements).map_err(|error| error.to_string())?;
    Ok(codegen::generate(&program))
}

fn assert_same_program(source: &str, name: &str) {
    let expected = compile_with_fixed_positions(source);
    let formatted = format_source(source).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(compile_with_fixed_positions(&formatted), expected, "{name}");
    assert_eq!(
        format_source(&formatted).expect("parse again"),
        formatted,
        "{name}"
    );

    let deformed: String = source
        .lines()
        .map(|line| format!("\t{} \t\r\n", line.trim_start()))
        .collect();
    assert_eq!(compile_with_fixed_positions(&deformed), expected, "{name}");
    assert_eq!(
        format_source(&deformed).expect("format deformed source"),
        formatted,
        "{name}"
    );
}

#[test]
fn formatting_preserves_generated_rust_and_diagnostics_at_fixed_positions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for directory in ["examples", "examples/roster", "benches/workloads"] {
        let paths = fs::read_dir(root.join(directory)).expect("read checked-in programs");
        for entry in paths {
            let path = entry.expect("read directory entry").path();
            if path
                .extension()
                .is_some_and(|extension| extension == "ngbl")
            {
                let source = fs::read_to_string(&path).expect("read program");
                assert_same_program(&source, &path.display().to_string());
            }
        }
    }
    let reference = include_str!("../../docs/reference/language.md");
    for (index, fence) in reference.split("\n```ngbl\n").skip(1).enumerate() {
        let (source, _) = fence.split_once("\n```").expect("close reference fence");
        assert_same_program(source, &format!("reference example {}", index + 1));
    }
    for source in [
        "show dictionary 1 to [\n1,2],3 to [3] end\nshow (from item in [4,5]\ntransform each item+1\nend from\n)\n",
        "if not (\n1 is equal to 02)\nLet d be dictionary\n1 to from item in [01,2,]\ntransform each item+1\nend from\nend dictionary.\nshow dictionary 1 to 2,3 to 4 end\nend if\n",
        "show 1+\"text\"\n",
        "let item=[1,2,]\nshow   missing\n",
    ] {
        assert_same_program(source, source);
    }
}

#[test]
fn formatting_preserves_records_and_read_statements() {
    for source in [
        "record Student\nname :Text\n\n\nmarks:List of Integer\nend record\nvar ana=Student (name:\"Ana\",\nmarks : [91])\nset name  of ana to \"Bea\"\nshow [ana,Student(\nmarks:[\n1,2],name:name of(ana)\n)]\n",
        "Record Student :\nname :Text\nEnd .\nRead name from argument 1 as Text .\nShow Student (name:name\n) .\n",
        "read path from argument 1 as Text\nread scores from file(\npath) as Dictionary of Text to Integer\nshow scores\n",
        "record Odd\nEnd :Integer\nend\nfunction Record (x:Integer) returns Integer\nreturn x\nend\nlet read=Record (1)\nshow Odd (End:read)\n",
    ] {
        compile_with_fixed_positions(source).expect("accept the program");
        assert_same_program(source, source);
    }
    for source in [
        "show Course (title:\"Art\")\n",
        "record Student\nname:Text\nscore:Integer\nend\nshow Student (score:1)\n",
    ] {
        compile_with_fixed_positions(source).expect_err("reject the program");
        assert_same_program(source, source);
    }
}

#[test]
fn formatting_preserves_recoverable_errors() {
    let declarations = "record Low\nvalue :Integer\nend\nfunction f (n:Integer) returns Integer or fails with Low\nif n<0\nfail with Low (value:n)\nend\nreturn try g (n) otherwise fail\nend\nFunction g (n:Integer) returns Integer or fails with Low :\nReturn n .\nEnd .\n";
    for source in [
        "show try f (1) otherwise(0-1)\nshow try f(\n1) otherwise fail\n",
        "try f (1) as value\n\nshow value\n\notherwise as problem\n\nshow value  of problem\nend try\n",
        "Try f (1) as value :\nIf true :\nFail with Low(value:value) .\nEnd .\nOtherwise :\nEnd .\n",
    ] {
        let source = format!("{declarations}{source}");
        compile_with_fixed_positions(&source).expect("accept the program");
        assert_same_program(&source, &source);
    }
}

#[test]
fn formatting_preserves_use_lines() {
    for source in [
        "use a ,b from \"people.ngbl\"\n\n\nshow a (b (1))\n",
        "Use from,use from \"../a b.ngbl\" .\nuse x from \"x.ngbl\"\nlet use=1\nShow use .\n",
    ] {
        let error = compile_with_fixed_positions(source).expect_err("the source has no files");
        assert!(error.starts_with("cannot find file"), "{error}");
        assert_same_program(source, source);
    }
}

fn plain_literal(rest: &str) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut characters = rest.char_indices();
    while let Some((index, character)) = characters.next() {
        match character {
            '"' => return Some((value, index + 1)),
            '\\' => match characters.next()?.1 {
                'n' => value.push('\n'),
                'r' => value.push('\r'),
                't' => value.push('\t'),
                escaped @ ('"' | '\\') => value.push(escaped),
                _ => return None,
            },
            character => value.push(character),
        }
    }
    None
}

fn string_literals(rust: &str) -> Vec<String> {
    let mut literals = Vec::new();
    let mut rest = rust;
    while let Some(quote) = rest.find('"') {
        let (before, literal) = rest.split_at(quote);
        let literal = &literal[1..];
        let hashes = before.len() - before.trim_end_matches('#').len();
        if before.trim_end_matches('#').ends_with('r') {
            let closing = format!("\"{}", "#".repeat(hashes));
            let (value, after) = literal
                .split_once(closing.as_str())
                .expect("close raw string literal");
            literals.push(value.to_owned());
            rest = after;
        } else if let Some((value, length)) = plain_literal(literal) {
            literals.push(value);
            rest = &literal[length..];
        } else {
            rest = literal;
        }
    }
    literals
}

#[test]
fn formatting_preserves_the_accepted_programs_in_the_tests() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut accepted = 0;
    for entry in fs::read_dir(directory).expect("read test directory") {
        let path = entry.expect("read directory entry").path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let rust = fs::read_to_string(&path).expect("read test file");
        for source in string_literals(&rust) {
            if source.contains('\n') && compile_with_fixed_positions(&source).is_ok() {
                assert_same_program(&source, &format!("{}: {source}", path.display()));
                accepted += 1;
            }
        }
    }
    assert!(accepted > 100, "found only {accepted} accepted programs");
}
