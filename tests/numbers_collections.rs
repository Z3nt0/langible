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
        "langible-numbers-{}-{}",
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

fn assert_rejected(source: &str, expected: &str) {
    let error = match compile(source) {
        Ok(_) => panic!("invalid source was accepted: {source}"),
        Err(error) => error,
    };
    assert!(error.to_string().contains(expected), "{source}: {error}");
    assert!(error.position().line > 0);
    assert!(error.position().column > 0);
}

#[test]
fn displays_integer_literals_instead_of_rejecting_them() {
    assert_output("show 42", "42\n");
}

#[test]
fn evaluates_checked_arithmetic_with_precedence_and_signed_bounds() {
    assert_output(
        "var total = 10\nset total to total + 2 * 3\nshow total\nshow (10 + 2) * 3\nshow quotient(7, 3)\nshow quotient(-7, 3)\nshow remainder(-7, 3)\nshow remainder(7, -3)\nshow 20 - 5 - 3\nshow -9223372036854775808\nshow 9223372036854775807\nshow 00042\n",
        "16\n36\n2\n-2\n-1\n1\n12\n-9223372036854775808\n9223372036854775807\n42\n",
    );
}

#[test]
fn compares_integers_and_preserves_boolean_binding_types() {
    assert_output(
        "show 1 < 2\nshow 2 <= 2\nshow 3 > 2\nshow 3 >= 4\nshow 1 + 2 is 3\nshow 2 is not 2\nvar matched = 1 < 2\nset matched to 2 < 1\nshow matched\n",
        "true\ntrue\ntrue\nfalse\ntrue\nfalse\nfalse\n",
    );
}

#[test]
fn large_literals_preserve_snapshots_and_computed_item_errors() {
    let items = "7, ".repeat(1_000);
    let source = format!(
        "var values = [-9223372036854775808, {items}9223372036854775807]\n\
         let saved = values\n\
         set values to values removing first item\n\
         show first item in saved\n\
         show length of values\n\
         show first item in values\n\
         show last item in values\n\
         show [quotient(1, 0), {items}9223372036854775807 + 1]"
    );
    let output = run(&source);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        output.stdout,
        b"-9223372036854775808\n1001\n7\n9223372036854775807\n"
    );
    assert_eq!(output.stderr, b"runtime error at 8:7: division by zero\n");
}

#[test]
fn filters_transforms_preserves_duplicates_and_handles_no_matches() {
    assert_output(
        "let scores = [72, 91, 84]\nlet adjusted = from score in scores\n keep where score >= 80\n transform each score + 5\nend\nshow adjusted\nshow scores\nlet repeated = from value in [84, 84, 72]\n keep where value >= 80\n transform each value + 5\nend\nshow repeated\nlet empty = from value in [72, 79]\n keep where value >= 80\nend\nshow empty\n",
        "[96, 89]\n[72, 91, 84]\n[89, 89]\n[]\n",
    );
}

#[test]
fn runs_the_sentence_pipeline_example_verbatim() {
    assert_output(
        include_str!("../examples/sentence-pipeline.ngbl"),
        "[96, 89]\n",
    );
}

#[test]
fn runs_the_collections_example_verbatim() {
    assert_output(
        include_str!("../examples/collections.ngbl"),
        "[96, 89]\n[89, 96]\n[72, 91, 84]\n",
    );
}

#[test]
fn runs_the_numbers_example_verbatim() {
    assert_output(
        include_str!("../examples/numbers.ngbl"),
        "1\n36\n-2\ntrue\n",
    );
}

#[test]
fn runs_the_linear_search_example_verbatim() {
    assert_output(include_str!("../examples/linear-search.ngbl"), "2\n0\n0\n");
}

#[test]
fn sentence_stages_use_current_items_and_preserve_the_source() {
    assert_output(
        "Let results be [2, 3, 3].\nlet result = 99\nFrom results:\n    Add -1 to each result.\n    Keep results of at least 2.\n    Save as adjusted.\nEnd.\nShow adjusted.\nShow results.\nShow result.",
        "[2, 2]\n[2, 3, 3]\n99\n",
    );
}

#[test]
fn sentence_pipelines_reject_name_mismatches_and_missing_punctuation() {
    let example = include_str!("../examples/sentence-pipeline.ngbl");
    for (from, to, error) in [
        (
            "Keep scores",
            "Keep grades",
            "expected 'scores' after 'Keep'",
        ),
        (
            "each score.",
            "each scores.",
            "expected 'score' after 'each'",
        ),
        (
            "From scores:",
            "From scores",
            "expected ':' after the source name",
        ),
        ("least 80.", "least 80", "expected '.' after the sentence"),
        ("End.", "End", "expected '.' after the sentence"),
        ("End.\n", "", "expected 'End.' after 'Save as'"),
    ] {
        assert_rejected(&example.replace(from, to), error);
    }
}

#[test]
fn sentence_pipelines_use_list_validation_and_checked_addition() {
    let example = include_str!("../examples/sentence-pipeline.ngbl");
    assert_rejected(
        &example.replace("[72, 91, 84]", "80"),
        "expected integer list, found integer",
    );
    let source = example.replace("[72, 91, 84]", "[9223372036854775807]");
    let output = run(&source);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.trim_end(), "runtime error at 5:5: integer overflow");
}

#[test]
fn applies_take_and_sort_in_written_order() {
    assert_output(
        "let first = from n in [3, 1, 2]\n take 2\n sort ascending\nend\nlet smallest = from n in [3, 1, 2]\n sort ascending\n take 2\nend\nshow first\nshow smallest\n",
        "[1, 3]\n[1, 2]\n",
    );
}

#[test]
fn later_stages_see_transformed_items() {
    assert_output(
        "let result = from n in [1, 2, 3]\n transform each n * 2\n keep where n > 2\n take 1\nend\nshow result",
        "[4]\n",
    );
}

#[test]
fn list_assignments_and_pipelines_preserve_snapshots() {
    assert_output(
        "var values = [3, 1, 2]\nlet snapshot = values\nlet sorted = from n in values\n sort ascending\nend\nset values to [9]\nshow sorted\nshow snapshot\nshow values",
        "[1, 2, 3]\n[3, 1, 2]\n[9]\n",
    );
}

#[test]
fn handles_empty_lists_multiline_literals_and_large_counts() {
    assert_output(
        "let empty = []\nshow empty\nlet values = [\n 3,\n 1, 1,\n]\nlet all = from n in values\n take 9223372036854775807\n sort ascending\nend\nshow all\nlet none = from n in values\n take 0\nend\nshow none\nlet still_empty = from n in empty\n transform each n + 1\n sort ascending\nend\nshow still_empty",
        "[]\n[1, 1, 3]\n[]\n[]\n",
    );
}

#[test]
fn reads_list_lengths_and_one_based_positions() {
    assert_output(
        concat!(
            "function pair() returns List of Integer\n    return [72, 91]\nend function\n",
            "let scores = [72, 91, 91]\n",
            "show length of []\nshow length of scores\n",
            "show item at position 1 in scores\n",
            "show item at position 1 + 2 in (scores)\n",
            "show item at position 2 in (pair()) + 5\n",
            "show item at position item at position 1 in [2] in [72, 91]\n",
            "show length of (from score in scores\n    keep where score >= 80\nend)",
        ),
        "0\n3\n72\n91\n96\n91\n2\n",
    );
}

#[test]
fn list_access_words_remain_available_as_names() {
    assert_output(
        "function length(values: List of Integer) returns Integer\n    return length of values\nend function\nlet of = [72, 91]\nlet item = 1\nlet at = 0\nlet position = 1\nshow length(of)\nshow item at position item + at + position in of",
        "2\n91\n",
    );
}

#[test]
fn rejects_invalid_list_access_operands() {
    for (source, expected) in [
        (
            "show length of (72)",
            "expected integer list, found integer",
        ),
        (
            "show item at position 1 in (true)",
            "expected integer list, found boolean",
        ),
        (
            "show item at position true in [72]",
            "expected integer, found boolean",
        ),
        ("show item at position 1 [72]", "expected 'in'"),
        ("show length of pair()", "parenthesize a call"),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn reports_out_of_range_positions_at_the_indexed_read() {
    for (index, list, length) in [
        ("-9223372036854775808", "[72, 91]", 2),
        ("-1", "[72, 91]", 2),
        ("0", "[72, 91]", 2),
        ("3", "[72, 91]", 2),
        ("9223372036854775807", "[72, 91]", 2),
        ("1", "[]", 0),
    ] {
        let output = run(&format!("show item at position {index} in {list}"));
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim_end(),
            format!(
                "runtime error at 1:6: position {index} is out of range for a list of length {length}"
            ),
        );
    }
}

#[test]
fn evaluates_the_position_before_the_list() {
    let output = run("show item at position quotient(1, 0) in [9223372036854775807 + 1]");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim_end(),
        "runtime error at 1:23: division by zero",
    );
}

#[test]
fn binary_search_handles_boundaries_and_missing_targets() {
    let source = concat!(
        include_str!("../examples/binary-search.ngbl"),
        "\nShow binary_search(scores, 85).",
        "\nshow binary_search(scores, 72)",
        "\nshow binary_search(scores, 91)",
        "\nshow binary_search(scores, 60)",
        "\nshow binary_search(scores, 100)",
        "\nshow binary_search([91], 91)",
        "\nshow binary_search([91], 60)",
        "\nshow binary_search([], 84)",
    );
    assert_output(
        source,
        "true\nfalse\ntrue\ntrue\nfalse\nfalse\ntrue\nfalse\nfalse\n",
    );
}

#[test]
fn reads_outer_bindings_and_supports_nested_pipeline_sources() {
    assert_output(
        "let factor = 2\nlet values = from x in [1, 2, 3]\n keep where x > 1\n transform each x * factor\nend\nlet result = from outer in from inner in values\n transform each inner + 1\nend\n keep where outer > 5\nend\nshow result",
        "[7]\n",
    );
}

#[test]
fn preserves_contextual_words_as_existing_binding_names() {
    assert_output(
        "let from = \"source\"\nlet keep = \"retain\"\nshow from\nshow keep\nlet take = 2\nlet result = from where in [3, 1, 2]\n take take\n transform each where + 1\nend\nshow result",
        "source\nretain\n[4, 2]\n",
    );
}

#[test]
fn preserves_text_value_snapshots_when_a_variable_changes() {
    assert_output(
        "var original = \"before\"\nlet snapshot = original\nset original to \"after\"\nshow snapshot\nshow original",
        "before\nafter\n",
    );
}

#[test]
fn rejects_type_changes_and_invalid_stage_types() {
    for (source, expected) in [
        ("var n = 1\nset n to \"text\"", "expected integer"),
        ("let values = [1, \"text\"]", "expected integer"),
        ("show [[1]]", "expected integer"),
        ("show 1 + \"text\"", "expected integer"),
        ("show 1 < 2 < 3", "parentheses"),
        ("let result = from n in 1\nend", "expected integer list"),
        (
            "let result = from n in [1]\n keep where n\nend",
            "expected boolean",
        ),
        (
            "let result = from n in [1]\n transform each \"text\"\nend",
            "expected integer",
        ),
        (
            "let result = from n in [1]\n take \"one\"\nend",
            "expected integer",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_scope_leaks_and_shadowing() {
    for (source, expected) in [
        ("let result = from n in [1]\nend\nshow n", "unknown name"),
        (
            "let n = 1\nlet result = from n in [1]\nend",
            "already declared",
        ),
        ("let result = from n in [1]\n take n\nend", "unknown name"),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_invalid_literals_blocks_and_list_syntax() {
    for (source, expected) in [
        ("show 9223372036854775808", "signed 64-bit"),
        ("show -9223372036854775809", "signed 64-bit"),
        ("show 99999999999999999999999999999999", "signed 64-bit"),
        ("show 1.5", "fractional numbers"),
        (
            "let result = from n in [1]\n keep where n > 0",
            "expected 'end'",
        ),
        (
            "let result = from n in [1] keep where n > 0\nend",
            "expected a newline",
        ),
        ("show [1, 2", "expected ']'"),
        ("show [1 2]", "expected ',' or ']'"),
        (
            "let result = from n in [1]\n map n\nend",
            "collection stage",
        ),
        (
            "let result = from n in [1]\nend show result",
            "expected a newline",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn reports_checked_arithmetic_errors_without_rust_panics() {
    for (expression, expected) in [
        ("9223372036854775807 + 1", "integer overflow"),
        ("-9223372036854775808 - 1", "integer overflow"),
        ("9223372036854775807 * 2", "integer overflow"),
        ("-(-9223372036854775808)", "integer overflow"),
        ("quotient(-9223372036854775808, -1)", "integer overflow"),
        ("remainder(-9223372036854775808, -1)", "integer overflow"),
        ("quotient(1, 0)", "division by zero"),
        ("remainder(1, 0)", "division by zero"),
    ] {
        let source = format!("show {expression}");
        assert!(
            compile(&source).is_ok(),
            "valid typed source should pass check"
        );
        let output = run(&source);
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{source}: {error}");
        assert!(error.contains(expected), "{source}: {error}");
        assert!(error.contains("runtime error at 1:"), "{error}");
        assert!(!error.contains("panicked"));
        assert!(!error.contains("stack backtrace"));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn reports_runtime_operator_positions_and_left_to_right_errors() {
    let output = run("show quotient(1, 0) + (9223372036854775807 + 1)");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("runtime error at 1:6: division by zero")
    );
}

#[test]
fn rejects_negative_take_counts_and_evaluates_empty_input_counts() {
    let output = run("let count = -1\nlet result = from n in [1]\n take count\nend\nshow result");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("take count must not be negative"));
    let output = run("let result = from n in []\n take 9223372036854775807 + 1\nend\nshow result");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("integer overflow"));
}

#[test]
fn preserves_eager_stage_errors_and_skips_filtered_out_items() {
    let output = run(
        "let result = from n in [0]\n transform each quotient(10, n)\n take 0\nend\nshow result",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("division by zero"));
    assert_output(
        "let result = from n in [0]\n take 0\n transform each quotient(10, n)\nend\nshow result",
        "[]\n",
    );
    assert_output(
        "let result = from n in [0]\n keep where n > 0\n transform each quotient(10, n)\nend\nshow result",
        "[]\n",
    );
}

#[test]
fn rejects_excessive_parenthesis_and_operator_nesting() {
    let parentheses = format!("show {}1{}", "(".repeat(140), ")".repeat(140));
    assert_rejected(&parentheses, "nesting");
    let chain = format!("show 1{}", " + 1".repeat(140));
    assert_rejected(&chain, "nesting");
}
