use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-plain-wording-{}-{}.ngbl",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::File::create_new(&path).expect("exclusive source path");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_langible"))
        .env("LANGIBLE_NO_CACHE", "1")
        .arg("run")
        .arg(&path)
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("run compiler");
    fs::remove_file(path).expect("clean up source");
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{source}");
    assert_eq!(output.status.code(), Some(i32::from(!stderr.is_empty())));
    assert_eq!(String::from_utf8_lossy(&output.stdout), stdout, "{source}");
}

fn rejected_at(source: &str, line: usize, column: usize, message: &str) {
    let error = compile(source)
        .err()
        .unwrap_or_else(|| panic!("accepted: {source}"));
    assert_eq!(
        (error.position().line, error.position().column),
        (line, column),
        "{source}: {error}"
    );
    assert!(
        error.to_string().contains(message),
        "{source}: expected '{message}' in '{error}'"
    );
}

#[test]
fn is_and_is_not_compare_integers_text_and_booleans() {
    run(
        "show 3 is 3\nshow 3 is not 3\nshow \"Ana\" is \"Ana\"\nshow \"Ana\" is \"ana\"\nshow true is not false\nlet passed = 5 > 3\nshow passed is true\nshow first item in [\"Mill\"] is \"Mill\"",
        "true\nfalse\ntrue\nfalse\ntrue\ntrue\ntrue\n",
        "",
    );
}

#[test]
fn word_comparisons_form_a_complete_set() {
    run(
        "show 2 is equal to 2\nshow 2 is not equal to 3\nshow 5 is greater than 4\nshow 4 is greater than 4\nshow 4 is at least 4\nshow 3 is at least 4\nshow 3 is less than 4\nshow 4 is at most 4",
        "true\ntrue\ntrue\nfalse\ntrue\nfalse\ntrue\ntrue\n",
        "",
    );
}

#[test]
fn text_equality_selects_branches() {
    run(
        "let target = \"Mill\"\nfor each place in [\"Harbor\", \"Mill\"]\n    if place is target\n        show \"found\"\n    else if place is not \"Harbor\"\n        show \"other\"\n    end if\nend for\nvar lines = 0\nrepeat 3 times\n    set lines to lines + 1\nend repeat\nshow lines",
        "found\n3\n",
        "",
    );
}

#[test]
fn rejects_the_equality_symbols_and_names_the_words() {
    rejected_at("show 3 == 3", 1, 8, "a is b");
    rejected_at("show 3 != 3", 1, 8, "a is not b");
}

#[test]
fn rejects_comparing_values_of_different_types() {
    rejected_at(
        "show 1 is \"one\"",
        1,
        8,
        "cannot compare integer with text",
    );
    rejected_at(
        "show true is 1",
        1,
        11,
        "cannot compare boolean with integer",
    );
    rejected_at("show [1] is [1]", 1, 10, "cannot compare");
    rejected_at("show \"a\" is less than \"b\"", 1, 6, "expected integer");
}

#[test]
fn comparisons_do_not_chain_without_parentheses() {
    rejected_at("show 1 is 1 is true", 1, 13, "parentheses");
    rejected_at("show 1 < 2 is true", 1, 12, "parentheses");
    rejected_at("show not 1 is 2", 1, 6, "parentheses");
    run("show (1 is 1) is true", "true\n", "");
}

#[test]
fn repeat_runs_the_body_a_counted_number_of_times() {
    run(
        "var lines = 0\nrepeat 3 times\n    set lines to lines + 1\nend repeat\nshow lines\nrepeat 0 times\n    show quotient(1, 0)\nend repeat\nshow \"done\"",
        "3\ndone\n",
        "",
    );
}

#[test]
fn repeat_evaluates_its_count_once() {
    run(
        "var count = 2\nvar rounds = 0\nrepeat count times\n    set count to count + 1\n    set rounds to rounds + 1\nend repeat\nshow rounds\nshow count",
        "2\n4\n",
        "",
    );
}

#[test]
fn a_negative_repeat_count_is_a_runtime_error_at_the_count() {
    run(
        "show \"start\"\nrepeat -1 times\n    show \"never\"\nend repeat",
        "start\n",
        "runtime error at 2:8: repeat count must not be negative\n",
    );
}

#[test]
fn rejects_a_repeat_count_that_is_not_an_integer() {
    rejected_at(
        "repeat \"3\" times\n    show 1\nend repeat",
        1,
        8,
        "expected integer, found text",
    );
}

#[test]
fn nested_repeats_multiply_and_bare_end_closes_a_repeat() {
    run(
        "var n = 0\nrepeat 2 times\n    repeat 3 times\n        set n to n + 1\n    end repeat\nend repeat\nshow n\nrepeat 1 times\n    show \"once\"\nend",
        "6\nonce\n",
        "",
    );
}

#[test]
fn the_sentence_form_of_repeat_runs_its_body() {
    run(
        "Let n start at 0.\nRepeat 2 times:\n    Set n to n + 1.\nEnd.\nShow n.\nShow n is 2.",
        "2\ntrue\n",
        "",
    );
}

#[test]
fn return_inside_repeat_leaves_the_function() {
    run(
        "function first_over(limit: Integer) returns Integer\n    var n = 0\n    repeat 10 times\n        set n to n + 1\n        if n > limit\n            return n\n        end if\n    end repeat\n    return 0\nend function\nshow first_over(3)",
        "4\n",
        "",
    );
}

#[test]
fn rejects_a_repeat_closed_by_another_label() {
    rejected_at("repeat 2 times\n    show 1\nend while", 3, 1, "end while");
}

#[test]
fn new_words_remain_usable_as_names() {
    run(
        "let is = 1\nlet repeat = 2\nlet times = 3\nlet equal = 4\nshow is + repeat + times + equal\nshow is is 1\nshow repeat is not times",
        "10\ntrue\ntrue\n",
        "",
    );
}
