use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-list-updates-{}-{}.ngbl",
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

fn rejected_at(source: &str, line: usize, column: usize) {
    let error = compile(source)
        .err()
        .unwrap_or_else(|| panic!("accepted: {source}"));
    assert_eq!(
        (error.position().line, error.position().column),
        (line, column),
        "{source}: {error}"
    );
}

fn rejected(source: &str) {
    assert!(compile(source).is_err(), "accepted: {source}");
}

#[test]
fn adding_puts_the_value_at_the_end() {
    run(
        "show [1, 2] adding 3\nshow [] adding 3",
        "[1, 2, 3]\n[3]\n",
        "",
    );
}

#[test]
fn removing_drops_the_first_or_last_item() {
    run(
        "show [1, 2, 3] removing first item\nshow [1, 2, 3] removing last item\nshow [5] removing first item\nshow [5] removing last item",
        "[2, 3]\n[1, 2]\n[]\n[]\n",
        "",
    );
}

#[test]
fn reads_the_first_and_last_items() {
    run(
        "show first item in [4, 9]\nshow last item in [4, 9]\nshow first item in [7]\nlet values = [3, 8]\nshow last item in values\nshow first item in (values adding 1)",
        "4\n9\n7\n8\n3\n",
        "",
    );
}

#[test]
fn a_list_works_as_a_queue_and_a_stack() {
    run(
        "var queue = [1]\nset queue to queue adding 4\nset queue to queue adding 9\nshow first item in queue\nset queue to queue removing first item\nshow queue\nvar stack = [1]\nset stack to stack adding 7\nshow last item in stack\nset stack to stack removing last item\nshow stack",
        "1\n[4, 9]\n7\n[1]\n",
        "",
    );
}

#[test]
fn removing_from_an_empty_list_is_a_runtime_error_at_the_update() {
    run(
        "show [] removing first item",
        "",
        "runtime error at 1:9: cannot remove the first item of an empty list\n",
    );
    run(
        "show 1\nshow [] removing last item",
        "1\n",
        "runtime error at 2:9: cannot remove the last item of an empty list\n",
    );
    run(
        "var stack = [1]\nset stack to stack removing last item\nset stack to stack removing last item",
        "",
        "runtime error at 3:20: cannot remove the last item of an empty list\n",
    );
}

#[test]
fn reading_an_empty_list_is_a_runtime_error_at_the_read() {
    run(
        "show first item in []",
        "",
        "runtime error at 1:6: cannot read the first item of an empty list\n",
    );
    run(
        "show last item in []",
        "",
        "runtime error at 1:6: cannot read the last item of an empty list\n",
    );
}

#[test]
fn updates_leave_the_original_list_unchanged() {
    run(
        "let original = [1, 2]\nlet longer = original adding 3\nlet shorter = original removing first item\nshow longer\nshow shorter\nshow original",
        "[1, 2, 3]\n[2]\n[1, 2]\n",
        "",
    );
}

#[test]
fn a_loop_keeps_its_snapshot_while_the_source_list_changes() {
    run(
        "var queue = [1, 2]\nfor each value in queue\n    set queue to queue adding value\nend for\nshow queue",
        "[1, 2, 1, 2]\n",
        "",
    );
}

#[test]
fn updates_group_after_arithmetic_and_apply_left_to_right() {
    run(
        "show [1] adding 2 + 3\nshow [1] adding 2 removing first item\nshow [1, 2, 3] removing first item removing last item\nlet place = 4\nshow [] adding place * 2",
        "[1, 5]\n[2]\n[2]\n[8]\n",
        "",
    );
}

#[test]
fn adding_evaluates_the_list_before_the_value() {
    run(
        "show ([] removing first item) adding quotient(1, 0)",
        "",
        "runtime error at 1:10: cannot remove the first item of an empty list\n",
    );
}

#[test]
fn rejects_values_and_sources_of_the_wrong_type() {
    rejected_at("show [1] adding \"two\"", 1, 17);
    rejected_at("show [1] adding true", 1, 17);
    rejected_at("show \"text\" removing first item", 1, 6);
    rejected_at("show true removing last item", 1, 6);
    rejected_at("show first item in 5", 1, 20);
    rejected_at("show last item in \"text\"", 1, 19);
}

#[test]
fn rejects_mixing_list_and_dictionary_update_forms() {
    rejected("show [1] adding 2 as 3");
    rejected("let scores = dictionary \"Ana\" to 1 end\nshow scores adding \"Ben\"");
    rejected("let scores = dictionary \"Ana\" to 1 end\nshow scores removing first item");
    rejected("let scores = dictionary \"Ana\" to 1 end\nshow scores removing last item");
    rejected("let scores = dictionary \"Ana\" to 1 end\nshow first item in scores");
}

#[test]
fn dictionary_removal_by_a_binding_named_first_is_unchanged() {
    run(
        "let first = \"Ana\"\nlet scores = dictionary \"Ana\" to 1, \"Ben\" to 2 end\nshow scores removing first\nlet counts = dictionary 1 to 10, 2 to 20 end\nlet last = 2\nshow counts removing last",
        "{\"Ben\" to 2}\n{1 to 10}\n",
        "",
    );
}

#[test]
fn first_last_and_item_remain_usable_as_names() {
    run(
        "let first = 1\nlet last = 2\nlet item = 3\nshow first + last + item\nshow item at position first in [7, 8]\nfunction first_of(values: List of Integer) returns Integer\n    return first item in values\nend function\nshow first_of([5, 6])",
        "6\n7\n5\n",
        "",
    );
}

#[test]
fn lists_cross_function_boundaries_as_values() {
    run(
        "function pushed(values: List of Integer, value: Integer) returns List of Integer\n    return values adding value\nend function\nfunction popped(values: List of Integer) returns List of Integer\n    return values removing last item\nend function\nlet stack = [1, 2]\nshow pushed(stack, 3)\nshow popped(stack)\nshow stack",
        "[1, 2, 3]\n[1]\n[1, 2]\n",
        "",
    );
}
