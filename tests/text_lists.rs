use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-text-lists-{}-{}.ngbl",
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
fn shows_a_text_list_with_quoted_items() {
    run(
        "show [\"Ana\", \"Ben\"]\nshow [\"a, b\"]\nshow [\"a\", \"b\"]",
        "[\"Ana\", \"Ben\"]\n[\"a, b\"]\n[\"a\", \"b\"]\n",
        "",
    );
}

#[test]
fn large_text_literals_preserve_escapes_and_order() {
    let items = r#""a\tb", "#.repeat(1_000);
    run(
        &format!(
            "let names = [{items}\"café\"]\nshow length of names\nshow first item in names\nshow last item in names"
        ),
        "1001\na\tb\ncafé\n",
        "",
    );
}

#[test]
fn shows_text_items_with_their_source_escapes() {
    run(
        r#"show ["say \"hi\"", "a\\b", "x\ty", "line\n"]"#,
        "[\"say \\\"hi\\\"\", \"a\\\\b\", \"x\\ty\", \"line\\n\"]\n",
        "",
    );
}

#[test]
fn shows_typed_empty_lists() {
    run(
        "show empty List of Text\nshow empty List of Integer\nshow length of empty List of Text",
        "[]\n[]\n0\n",
        "",
    );
}

#[test]
fn reads_length_positions_and_ends_of_a_text_list() {
    run(
        "let names = [\"Ana\", \"Ben\"]\nshow length of names\nshow item at position 2 in names\nshow first item in names\nshow last item in names\nshow item at position 1 in names\nshow names",
        "2\nBen\nAna\nBen\nAna\n[\"Ana\", \"Ben\"]\n",
        "",
    );
}

#[test]
fn adds_and_removes_text_items() {
    run(
        "show [\"Ana\"] adding \"Ben\"\nshow [\"Ana\", \"Ben\"] removing first item\nshow [\"Ana\", \"Ben\"] removing last item\nshow empty List of Text adding \"Cai\"",
        "[\"Ana\", \"Ben\"]\n[\"Ben\"]\n[\"Ana\"]\n[\"Cai\"]\n",
        "",
    );
}

#[test]
fn visits_each_text_item_in_order() {
    run(
        "var visitors = [\"Ana\", \"Ben\"]\nset visitors to visitors adding \"Cai\"\nshow first item in visitors\nshow length of visitors\nfor each name in visitors\n    show name\nend for\nshow visitors",
        "Ana\n3\nAna\nBen\nCai\n[\"Ana\", \"Ben\", \"Cai\"]\n",
        "",
    );
}

#[test]
fn a_text_list_works_as_a_queue_and_a_stack() {
    run(
        "var queue = [\"Ana\"]\nset queue to queue adding \"Ben\"\nset queue to queue removing first item\nshow queue\nvar stack = [\"Ana\", \"Ben\"]\nshow last item in stack\nset stack to stack removing last item\nshow stack",
        "[\"Ben\"]\nBen\n[\"Ana\"]\n",
        "",
    );
}

#[test]
fn text_list_updates_leave_the_original_unchanged() {
    run(
        "let original = [\"Ana\"]\nlet longer = original adding \"Ben\"\nshow longer\nshow original\nvar names = [\"Ana\"]\nfor each name in names\n    set names to names adding name\nend for\nshow names",
        "[\"Ana\", \"Ben\"]\n[\"Ana\"]\n[\"Ana\", \"Ana\"]\n",
        "",
    );
}

#[test]
fn reports_text_list_runtime_errors_with_the_existing_messages() {
    run(
        "show item at position 3 in [\"Ana\", \"Ben\"]",
        "",
        "runtime error at 1:6: position 3 is out of range for a list of length 2\n",
    );
    run(
        "show first item in empty List of Text",
        "",
        "runtime error at 1:6: cannot read the first item of an empty list\n",
    );
    run(
        "show empty List of Text removing last item",
        "",
        "runtime error at 1:25: cannot remove the last item of an empty list\n",
    );
}

#[test]
fn a_text_list_binding_accepts_the_typed_empty_list() {
    run(
        "var names = [\"Ana\"]\nset names to empty List of Text\nshow names\nset names to names adding \"Ben\"\nshow names",
        "[]\n[\"Ben\"]\n",
        "",
    );
}

#[test]
fn the_bare_empty_list_stays_a_list_of_integers() {
    run(
        "var values = []\nset values to values adding 4\nshow values\nvar numbers = [1]\nset numbers to empty List of Integer\nshow numbers",
        "[4]\n[]\n",
        "",
    );
}

#[test]
fn text_lists_cross_function_boundaries_as_values() {
    run(
        "function greeted(names: List of Text, name: Text) returns List of Text\n    return names adding name\nend function\nfunction first_name(names: List of Text) returns Text\n    return first item in names\nend function\nlet names = [\"Ana\"]\nshow greeted(names, \"Ben\")\nshow first_name(names)\nshow names",
        "[\"Ana\", \"Ben\"]\nAna\n[\"Ana\"]\n",
        "",
    );
}

#[test]
fn dictionaries_hold_text_lists() {
    run(
        "let roads = dictionary\n    \"Harbor\" to [\"Market\", \"Mill\"]\n    \"Market\" to [\"Harbor\"]\n    \"Mill\" to empty List of Text\nend dictionary\nshow lookup \"Harbor\" in roads otherwise empty List of Text\nshow lookup \"Quarry\" in roads otherwise empty List of Text\nshow roads\nfunction neighbors(place: Text, roads: Dictionary of Text to List of Text) returns List of Text\n    return lookup place in roads otherwise empty List of Text\nend function\nfor each place in neighbors(\"Harbor\", roads)\n    show place\nend for",
        "[\"Market\", \"Mill\"]\n[]\n{\"Harbor\" to [\"Market\", \"Mill\"], \"Market\" to [\"Harbor\"], \"Mill\" to []}\nMarket\nMill\n",
        "",
    );
}

#[test]
fn rejects_mixed_item_types_at_the_mismatched_item() {
    rejected_at("show [\"Ana\", 1]", 1, 14, "expected text, found integer");
    rejected_at("show [1, \"Ana\"]", 1, 10, "expected integer, found text");
}

#[test]
fn rejects_added_values_of_the_wrong_type() {
    rejected_at(
        "show [\"Ana\"] adding 1",
        1,
        21,
        "expected text, found integer",
    );
    rejected_at(
        "show [1] adding \"Ana\"",
        1,
        17,
        "expected integer, found text",
    );
}

#[test]
fn suggests_the_typed_empty_list_where_a_text_list_is_expected() {
    rejected_at(
        "var names = [\"Ana\"]\nset names to []",
        2,
        14,
        "empty List of Text",
    );
    rejected_at(
        "let roads = dictionary \"Harbor\" to [\"Market\"] end\nshow lookup \"Mill\" in roads otherwise []",
        2,
        39,
        "empty List of Text",
    );
}

#[test]
fn rejects_the_wrong_list_type_across_function_boundaries() {
    rejected_at(
        "function count(names: List of Text) returns Integer\n    return length of names\nend function\nshow count([1])",
        4,
        12,
        "expected text list, found integer list",
    );
    rejected_at(
        "function names_of(count: Integer) returns List of Text\n    return [count]\nend function\nshow names_of(1)",
        2,
        12,
        "expected text list, found integer list",
    );
}

#[test]
fn rejects_pipelines_over_text_lists() {
    rejected_at(
        "let names = [\"Ana\"]\nlet kept = from name in names\n    take 1\nend\nshow kept",
        2,
        25,
        "expected integer list, found text list",
    );
}

#[test]
fn rejects_unsupported_list_element_types_in_signatures() {
    rejected_at(
        "function f(flags: List of Boolean) returns Integer\n    return 1\nend function",
        1,
        27,
        "Text",
    );
    rejected_at(
        "function f(names: List of List of Text) returns Integer\n    return 1\nend function",
        1,
        27,
        "Text",
    );
}

#[test]
fn list_empty_and_text_remain_usable_as_names() {
    run(
        "let List = 1\nlet empty = 2\nlet Text = 3\nshow List + empty + Text\nshow empty",
        "6\n2\n",
        "",
    );
}

#[test]
fn named_routes_example_finds_the_fewest_steps_between_named_places() {
    let source = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/named-routes.ngbl"
    ))
    .expect("read the named-routes example");
    assert!(source.contains("List of Text"), "{source}");
    run(
        &source,
        "{\"Harbor\" to 0, \"Market\" to 1, \"Mill\" to 1, \"Quarry\" to 2, \"Tower\" to 3}\n",
        "",
    );
}
