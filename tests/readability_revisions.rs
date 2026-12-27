use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct SourceDirectory(PathBuf);

impl Drop for SourceDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the fixture directory can be cleaned");
    }
}

fn run(source: &str) -> Output {
    let directory = SourceDirectory(std::env::temp_dir().join(format!(
        "langible-readability-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    )));
    fs::create_dir(&directory.0).expect("a fixture directory can be created");
    let path = directory.0.join("program.ngbl");
    fs::write(&path, source).expect("source can be written");
    Command::new(env!("CARGO_BIN_EXE_langible"))
        .env("LANGIBLE_NO_CACHE", "1")
        .arg("run")
        .arg(path)
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("the compiler can be started")
}

fn assert_output(source: &str, expected: &str) {
    let output = run(source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected.as_bytes());
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_rejected_at(source: &str, expected: &str, line: usize, column: usize) {
    let error = match compile(source) {
        Ok(_) => panic!("invalid source was accepted: {source}"),
        Err(error) => error,
    };
    assert!(error.to_string().contains(expected), "{source}: {error}");
    assert_eq!(
        (error.position().line, error.position().column),
        (line, column),
        "{source}: {error}"
    );
}

#[test]
fn quotient_and_remainder_keep_truncating_integer_behavior() {
    assert_output(
        "show quotient(7, 2)\nshow remainder(-7, 2)\nshow quotient(-7, 2)\nshow remainder(7, -2)\nlet parts = from n in [7, 8, 9]\n transform each remainder(n, 2)\nend from\nshow parts",
        "3\n-1\n-3\n1\n[1, 0, 1]\n",
    );
}

#[test]
fn quotient_and_remainder_report_runtime_errors_at_the_call() {
    for (source, expected) in [
        (
            "show quotient(1, 0)",
            "runtime error at 1:6: division by zero",
        ),
        (
            "show remainder(1, 0)",
            "runtime error at 1:6: division by zero",
        ),
        (
            "show quotient(-9223372036854775808, -1)",
            "runtime error at 1:6: integer overflow",
        ),
    ] {
        assert!(compile(source).is_ok(), "valid source should pass check");
        let output = run(source);
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{source}: {error}");
        assert!(error.contains(expected), "{source}: {error}");
        assert!(!error.contains("panicked"), "{error}");
    }
}

#[test]
fn rejects_division_operators_and_names_their_replacements() {
    assert_rejected_at(
        "show 7 / 2",
        "'/' on Integer values would drop the fraction; use quotient(a, b) or remainder(a, b)",
        1,
        8,
    );
    assert_rejected_at(
        "let n = 7\nshow n % 2",
        "'%' is not an operator; use remainder(a, b)",
        2,
        8,
    );
}

#[test]
fn checks_quotient_and_remainder_calls_and_reserves_their_names() {
    for (source, expected, line, column) in [
        ("show quotient(1)", "expects 2 arguments", 1, 6),
        ("show remainder(1, 2, 3)", "expects 2 arguments", 1, 6),
        ("show quotient(true, 1)", "expected integer", 1, 15),
        ("show quotient", "expected '(' after 'quotient'", 1, 14),
        ("let quotient = 1", "reserved word", 1, 5),
        ("var remainder = 1", "reserved word", 1, 5),
        (
            "function quotient(n: Integer) returns Integer\n return n\nend function",
            "reserved word",
            1,
            10,
        ),
    ] {
        assert_rejected_at(source, expected, line, column);
    }
}

#[test]
fn accepts_explicitly_grouped_and_single_operator_boolean_chains() {
    assert_output(
        "show true or (false and false)\nshow (true or false) and false\nshow true and true and false\nshow false or false or true\nshow not (2 >= 3)\nshow not false\nshow not (true and false)\nshow not not true",
        "true\nfalse\nfalse\ntrue\ntrue\ntrue\ntrue\ntrue\n",
    );
}

#[test]
fn rejects_mixed_and_or_without_parentheses() {
    assert_rejected_at(
        "show true or false and false",
        "mixing 'and' and 'or' needs parentheses; this reads as '... or (... and ...)'",
        1,
        11,
    );
    assert_rejected_at(
        "show true and false or true",
        "mixing 'and' and 'or' needs parentheses; this reads as '(... and ...) or ...'",
        1,
        21,
    );
    assert_rejected_at(
        "let a = true\nif a or a and a\n show 1\nend if",
        "needs parentheses",
        2,
        6,
    );
}

#[test]
fn rejects_not_directly_before_a_comparison() {
    for (source, line, column) in [
        ("show not 2 >= 3", 1, 6),
        ("let n = 1\nshow not n is 1", 2, 6),
        ("show true and not 1 < 2", 1, 15),
    ] {
        assert_rejected_at(
            source,
            "'not' before a comparison needs parentheses; write 'not (...)'",
            line,
            column,
        );
    }
}
