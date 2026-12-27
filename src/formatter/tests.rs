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
    for directory in ["examples", "benches/workloads"] {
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
