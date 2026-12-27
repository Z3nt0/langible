use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

const CHECKED: &str = r#"record TooLow
    score: Integer
end record
function checked(score: Integer) returns Integer or fails with TooLow
    if score < 0
        fail with TooLow(score: score)
    end if
    return score
end function
"#;

const REFUSED: &str = r#"record TooLow
    score: Integer
end record
record Refused
    reason: Text
end record
function low() returns Integer or fails with TooLow
    fail with TooLow(score: 1)
end function
"#;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-recoverable-errors-{}-{}.ngbl",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::File::create_new(&path).expect("exclusive source path");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_langible"))
        .arg("run")
        .arg(&path)
        .env("RUST_BACKTRACE", "1")
        .env("LANGIBLE_NO_CACHE", "1")
        .output()
        .expect("run compiler");
    fs::remove_file(path).expect("clean up source");
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{source}");
    assert_eq!(output.status.code(), Some(i32::from(!stderr.is_empty())));
    assert_eq!(String::from_utf8_lossy(&output.stdout), stdout, "{source}");
}

fn run_checked(program: &str, stdout: &str) {
    run(&format!("{CHECKED}{program}"), stdout, "");
}

fn stops(program: &str, stdout: &str, stderr: &str) {
    run(
        &format!("{CHECKED}{program}"),
        stdout,
        &format!("{stderr}\n"),
    );
}

fn rejected(source: &str, expected: &str) {
    let error = compile(source)
        .err()
        .unwrap_or_else(|| panic!("accepted: {source}"));
    let position = error.position();
    assert_eq!(
        format!("{}:{}: error: {error}", position.line, position.column),
        expected,
        "{source}"
    );
}

fn checked_rejected(program: &str, expected: &str) {
    rejected(&format!("{CHECKED}{program}"), expected);
}

#[test]
fn the_proposal_falls_back_passes_on_and_handles_a_failure() {
    run(
        r#"record MissingName
    name: Text
end record

function score_for(name: Text, scores: Dictionary of Text to Integer) returns Integer or fails with MissingName
    if not (scores has key name)
        fail with MissingName(name: name)
    end if
    return lookup name in scores otherwise 0
end function

function total_of(first_name: Text, second_name: Text, scores: Dictionary of Text to Integer) returns Integer or fails with MissingName
    let first_score = try score_for(first_name, scores) otherwise fail
    let second_score = try score_for(second_name, scores) otherwise fail
    return first_score + second_score
end function

let scores = dictionary "Ana" to 91, "Ben" to 78 end

show try score_for("Zed", scores) otherwise 0

try total_of("Ana", "Zed", scores) as total
    show total
otherwise as problem
    show "No score for this name"
    show name of problem
end try
"#,
        "0\nNo score for this name\nZed\n",
        "",
    );
}

#[test]
fn missing_student_example_handles_and_replaces_failures() {
    let source = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/missing-student.ngbl"
    ))
    .expect("read the missing-student example");
    run(
        &source,
        "Student(name: \"Ben\", score: 91)\nNo student has this name\nZed\n19\n0\n",
        "",
    );
}

#[test]
fn a_fallback_replaces_a_failure_and_groups_like_lookup() {
    run_checked(
        r#"show try checked(5) otherwise 0
show try checked(-5) otherwise 0
show try checked(-5) otherwise 0 + 1
show try checked(-5) otherwise (0 + 2)
show try checked(5) otherwise quotient(1, 0)
show try checked(try checked(-1) otherwise 7) otherwise 0
show try checked(-1) otherwise try checked(-2) otherwise 8
show (try checked(-5) otherwise 3) is 3
show try checked(-5) otherwise -4 is less than 0
show [try checked(1) otherwise 0, try checked(-1) otherwise 0]
show dictionary try checked(-1) otherwise 6 to try checked(-1) otherwise 9 end
show lookup try checked(4) otherwise 0 in dictionary 4 to "four" end otherwise "none"
"#,
        "5\n0\n1\n2\n5\n7\n8\ntrue\ntrue\n[1, 0]\n{6 to 9}\nfour\n",
    );
}

#[test]
fn a_block_runs_one_branch() {
    run_checked(
        r#"try checked(5) as value
    show value
otherwise
    show "low"
end try
try checked(-5) as value
    show value
otherwise as problem
    show score of problem
end
Try checked(-5) as value:
    Show value.
Otherwise as problem:
    Show problem.
End.
try checked(1) as value
otherwise

    show "low"
end try
try checked(-6) as value
    show value
otherwise as value
    show score of value
end try
"#,
        "5\n-5\nTooLow(score: -5)\n-6\n",
    );
}

#[test]
fn a_pipeline_stage_can_use_a_fallback() {
    run_checked(
        r#"show from n in [3, -4]
    transform each try checked(n) otherwise 0
end
show from n in [3, -4]
    keep where (try checked(n) otherwise -1) >= 0
    take try checked(-1) otherwise 1
end
"#,
        "[3, 0]\n[3]\n",
    );
}

#[test]
fn passes_a_failure_to_the_caller_with_its_fields() {
    run_checked(
        r#"Function doubled(score: Integer) returns Integer or fails with TooLow:
    Let valid be try checked(score) otherwise fail.
    Return valid * 2.
End.
function quadrupled(score: Integer) returns Integer or fails with TooLow
    return 2 * try doubled(score) otherwise fail
end function
function kept(scores: List of Integer) returns List of Integer or fails with TooLow
    var result = []
    for each score in scores
        set result to result adding try checked(score) otherwise fail
    end for
    return from n in result
        transform each try doubled(n) otherwise fail
    end from
end function
show try quadrupled(3) otherwise 0
try quadrupled(-3) as value
    show value
otherwise as problem
    show score of problem
end try
show try kept([1, 2]) otherwise []
try kept([1, -2, -3]) as values
    show values
otherwise as problem
    show problem
end try
"#,
        "12\n-3\n[2, 4]\nTooLow(score: -2)\n",
    );
}

#[test]
fn a_block_can_change_or_pass_on_the_failure() {
    run(
        &format!(
            r#"{REFUSED}Function report() returns Integer or fails with Refused:
    Try low() as value:
        Return value.
    Otherwise as problem:
        If score of problem is 1:
            Fail with Refused(reason: "one").
        End.
        Return 0.
    End.
End.
function again() returns Integer or fails with TooLow
    try low() as value
        return value
    otherwise as problem
        fail with problem
    end try
end function
function forwarded(problem: TooLow) returns Text or fails with TooLow
    fail with problem
end function
try report() as value
    show value
otherwise as problem
    show reason of problem
end try
try again() as value
    show value
otherwise as problem
    show score of problem
end try
let first = TooLow(score: 9)
try forwarded(first) as value
    show value
otherwise as problem
    show problem
    show first
end try
"#
        ),
        "one\n1\nTooLow(score: 9)\nTooLow(score: 9)\n",
        "",
    );
}

#[test]
fn a_failure_in_the_first_branch_leaves_the_function() {
    run_checked(
        r#"function f(score: Integer) returns Text or fails with TooLow
    try checked(score) as value
        if value > 9
            fail with TooLow(score: value + 1)
        end if
        let again = try checked(value - 5) otherwise fail
        return "used"
    otherwise
        return "handled"
    end try
end function
for each score in [-1, 5, 3, 10]
    try f(score) as text
        show text
    otherwise as problem
        show problem
    end try
end for
"#,
        "handled\nused\nTooLow(score: -2)\nTooLow(score: 11)\n",
    );
}

#[test]
fn a_failure_leaves_loops_and_nested_blocks() {
    run_checked(
        r#"function search(kind: Integer) returns Integer or fails with TooLow
    var count = 0
    while kind is 1
        set count to count + 1
        if count is 3
            fail with TooLow(score: count)
        end if
    end while
    repeat 5 times
        set count to count + 1
        if kind is 2
            fail with TooLow(score: count + 10)
        end if
    end repeat
    for each n in [7, 8]
        for each key, value in dictionary n to n + 20 end
            if value > 27 and kind is 3
                fail with TooLow(score: value)
            end if
        end for
    end for
    return count
end function
for each kind in [1, 2, 3, 4]
    try search(kind) as count
        show count
    otherwise as problem
        show score of problem
    end try
end for
"#,
        "3\n11\n28\n5\n",
    );
}

#[test]
fn a_failure_or_a_covered_block_ends_every_path() {
    run_checked(
        r#"function never() returns Integer or fails with TooLow
    fail with TooLow(score: 0)
end function
function either(flag: Boolean) returns Integer or fails with TooLow
    if flag
        return 1
    else
        fail with TooLow(score: 2)
    end if
end function
function covered(score: Integer) returns Integer
    try checked(score) as value
        return value
    otherwise
        return 0
    end try
end function
function harmless() returns Text or fails with TooLow
    return "fine"
end function
show try never() otherwise 3
show try either(true) otherwise 4
show try either(false) otherwise 5
show covered(6)
show covered(-6)
show try harmless() otherwise "failed"
"#,
        "3\n1\n5\n6\n0\nfine\n",
    );
    for body in [
        "try checked(1) as value\nreturn value\notherwise\nend try",
        "try checked(1) as value\notherwise\nreturn 1\nend try",
        "while true\nfail with TooLow(score: 1)\nend while",
    ] {
        checked_rejected(
            &format!("function f() returns Integer or fails with TooLow\n{body}\nend function"),
            "10:10: error: function 'f' may finish without returning a value; every path must end with 'return' or 'fail with'",
        );
    }
}

#[test]
fn results_and_failures_can_hold_any_supported_value() {
    run(
        r#"record Problem
    text: Text
    marks: List of Integer
    tags: List of Text
    final: Boolean
end record
function names(ok: Boolean) returns List of Text or fails with Problem
    let result = ["Ana"]
    let problem = Problem(text: "say \"no\"", marks: [1, 2], tags: ["a"], final: true)
    if ok
        return result
    end if
    fail with problem
end function
function table(ok: Boolean) returns Dictionary of Text to Integer or fails with Problem
    let found = try names(ok) otherwise fail
    return dictionary first item in found to 1 end
end function
function same(ok: Boolean) returns Problem or fails with Problem
    let entries = try table(ok) otherwise fail
    return Problem(text: "made", marks: [], tags: empty List of Text, final: entries has key "Ana")
end function
show try names(true) otherwise empty List of Text
show try names(false) otherwise empty List of Text
show try table(true) otherwise empty Dictionary of Text to Integer
show try table(false) otherwise empty Dictionary of Text to Integer
show length of (try names(true) otherwise ["a", "b"])
for each ok in ["yes", "no"]
    try same(ok is "yes") as problem
        show text of problem
        show final of problem
    otherwise as problem
        show problem
        show marks of problem
    end try
end for
"#,
        r#"["Ana"]
[]
{"Ana" to 1}
{}
1
made
true
Problem(text: "say \"no\"", marks: [1, 2], tags: ["a"], final: true)
[1, 2]
"#,
        "",
    );
}

#[test]
fn a_failure_leaves_the_updated_binding_and_earlier_changes() {
    run_checked(
        r#"function f(scores: List of Integer, score: Integer) returns List of Integer or fails with TooLow
    let valid = try checked(score) otherwise fail
    return scores adding valid
end function
var scores = [1]
set scores to try f(scores, 2) otherwise scores
set scores to try f(scores, -3) otherwise scores
show scores
try f(scores, 4) as longer
    set scores to longer adding 5
    show longer
otherwise
    set scores to []
end try
show scores
try f(scores, -6) as longer
    set scores to []
otherwise as problem
    for each score in scores
        set scores to scores adding score of problem
    end for
end try
show scores
"#,
        "[1, 2]\n[1, 2, 4]\n[1, 2, 4, 5]\n[1, 2, 4, 5, -6, -6, -6, -6]\n",
    );
}

#[test]
fn a_loop_keeps_its_snapshot_when_a_branch_changes_the_source() {
    run_checked(
        r#"var scores = [1, -2]
for each score in scores
    try checked(score) as value
        set scores to scores adding value
    otherwise as problem
        set scores to scores adding score of problem
    end try
end for
show scores
"#,
        "[1, -2, 1, -2]\n",
    );
}

#[test]
fn unhandled_failures_stop_the_program_where_they_leave_it() {
    stops(
        "show try checked(-5) otherwise fail",
        "",
        "runtime error at 10:6: unhandled failure: TooLow(score: -5)",
    );
    stops(
        "fail with TooLow(score: 1)",
        "",
        "runtime error at 10:1: unhandled failure: TooLow(score: 1)",
    );
    stops(
        "show 1\nTry checked(-5) as value:\nShow value.\nOtherwise as problem:\nShow 2.\nFail with problem.\nEnd.\nshow 3",
        "1\n2\n",
        "runtime error at 15:1: unhandled failure: TooLow(score: -5)",
    );
    run(
        r#"record Missing
    name: Text
    line: Integer
end record
let missing = Missing(line: 2, name: "say \"Zed\"\n")
for each n in [1, 2]
    show n
    if n is 2
        fail with missing
    end if
end for
"#,
        "1\n2\n",
        "runtime error at 9:9: unhandled failure: Missing(name: \"say \\\"Zed\\\"\\n\", line: 2)\n",
    );
}

#[test]
fn runtime_errors_are_not_handled() {
    stops(
        "show try checked(quotient(1, 0)) otherwise 0",
        "",
        "runtime error at 10:18: division by zero",
    );
    stops(
        "show try checked(-5) otherwise quotient(1, 0)",
        "",
        "runtime error at 10:32: division by zero",
    );
    stops(
        r#"function broken(scores: List of Integer) returns Integer or fails with TooLow
    return first item in scores
end function
function outer() returns Integer or fails with TooLow
    try broken([]) as value
        return value
    otherwise
        return 1
    end try
end function
try outer() as value
    show value
otherwise
    show 2
end try
"#,
        "",
        "runtime error at 11:12: cannot read the first item of an empty list",
    );
}

#[test]
fn the_call_limit_still_stops_the_program() {
    let countdown = "function down(n: Integer) returns Integer or fails with TooLow
    if n is 1
        fail with TooLow(score: n)
    end if
    return try down(n - 1) otherwise fail
end function
";
    run_checked(
        &format!("{countdown}show try down(128) otherwise 7\nshow try down(128) otherwise 8\n"),
        "7\n8\n",
    );
    stops(
        &format!("{countdown}show try down(129) otherwise 7\n"),
        "",
        "runtime error at 14:16: function call depth exceeds 128",
    );
}

#[test]
fn failure_words_remain_usable_as_names() {
    run_checked(
        r#"record Entry
    try: Integer
    fail: Integer
    as: Integer
end record
let entry = Entry(try: 1, fail: 2, as: 3)
show try of (entry)
show try of entry + fail of entry + as of entry
var try = 3
let fail = 4
let fails = 5
let with = 6
let otherwise = 7
let as = 8
show try is (3)
show [try, fail, fails, with, otherwise, as]
set try to try + (1)
show (try)
show try
let table = dictionary 4 to 40 end
show lookup try in (table) otherwise 0
show lookup 9 in table otherwise fail
show lookup 4 in (table) otherwise otherwise
show [1] adding try adding (2)
show table adding (try + 1) as (5)
show table changing try to (6)
show table removing try
repeat try times
end repeat
show try checked(-1) otherwise (fail)
show try checked(-1) otherwise with
show try checked(try) otherwise otherwise
show from n in [1]
    transform each try
end
"#,
        "1\n6\ntrue\n[3, 4, 5, 6, 7, 8]\n4\n4\n40\n4\n40\n[1, 4, 2]\n{4 to 40, 5 to 5}\n{4 to 6}\n{}\n4\n6\n4\n[4]\n",
    );
    run_checked(
        r#"function try(n: Integer) returns Integer or fails with TooLow
    return try checked(n) otherwise fail
end function
function fail(n: Integer) returns Integer
    return n + 10
end function
show try try(1) otherwise 0
show try try(-1) otherwise fail(2)
try try(-1) as value
    show value
otherwise
    show fail(3)
end try
"#,
        "1\n12\n13\n",
    );
    run(
        r#"function try(n: Integer) returns Integer
    return n + 1
end function
function otherwise(n: Integer) returns Integer
    return n + 2
end function
show try(1)
show try (1) + otherwise(1)
"#,
        "2\n5\n",
        "",
    );
}

#[test]
fn rejects_calls_that_ignore_a_failure() {
    let ignored = "'checked' can fail; write 'try checked(...) otherwise ...' or use a 'try' block";
    checked_rejected("show checked(5)", &format!("10:6: error: {ignored}"));
    checked_rejected(
        "show try checked(checked(5)) otherwise 0",
        &format!("10:18: error: {ignored}"),
    );
    checked_rejected(
        "show try checked(5) otherwise checked(6)",
        &format!("10:31: error: {ignored}"),
    );
}

#[test]
fn rejects_try_without_a_failure_to_handle() {
    checked_rejected(
        "show try quotient(1, 0) otherwise 0",
        "10:6: error: 'quotient' does not declare 'or fails with', so 'try' has nothing to handle",
    );
    checked_rejected(
        "function safe() returns Integer\nreturn 1\nend function\ntry safe() as value\nshow value\notherwise\nend try",
        "13:1: error: 'safe' does not declare 'or fails with', so 'try' has nothing to handle",
    );
    checked_rejected(
        "show try missing(1) otherwise 0",
        "10:10: error: unknown function 'missing'",
    );
    checked_rejected(
        "try 5 as value",
        "10:5: error: expected a function call after 'try'",
    );
    checked_rejected(
        "show try TooLow(score: 1) otherwise 0",
        "10:10: error: expected a function call after 'try'",
    );
}

#[test]
fn rejects_malformed_try_expressions() {
    for (program, expected) in [
        (
            "show try checked(5)",
            "10:20: error: expected 'otherwise' after the 'try' call; give a fallback or write 'otherwise fail'",
        ),
        (
            "show try checked(5) otherwise \"none\"",
            "10:31: error: expected integer, found text",
        ),
        (
            "show try checked(\"5\") otherwise 0",
            "10:18: error: expected integer, found text",
        ),
        (
            "show try checked() otherwise 0",
            "10:10: error: function 'checked' expects 1 arguments, found 0",
        ),
    ] {
        checked_rejected(program, expected);
    }
}

#[test]
fn rejects_malformed_try_blocks() {
    for (program, expected) in [
        (
            "try checked(5)\nshow 1\nend try",
            "10:15: error: expected 'as' and a name after the 'try' call",
        ),
        (
            "try checked(5) as value\nshow value\nend try",
            "12:1: error: expected 'otherwise' before 'end'; a 'try' block must say what happens on failure",
        ),
        (
            "Try checked(5) as value:\nShow value.\nEnd.",
            "12:1: error: expected 'Otherwise' before 'End'; a 'Try' block must say what happens on failure",
        ),
        (
            "try checked(5) as value\nshow value\notherwise\nshow value\nend try",
            "13:6: error: unknown name 'value'",
        ),
        (
            "try checked(5) as value\notherwise as problem\nend try\nshow problem",
            "13:6: error: unknown name 'problem'",
        ),
        (
            "let value = 1\ntry checked(5) as value\notherwise\nend try",
            "11:19: error: name 'value' is already declared",
        ),
        (
            "try checked(5) as value\nset value to 1\notherwise\nend try",
            "11:5: error: cannot update immutable binding 'value'; declare it with 'var' or 'Let ... start at' to allow updates",
        ),
        (
            "try checked(5) as value\notherwise 0\nend try",
            "11:11: error: expected 'as' and a name, or a newline, after 'otherwise'",
        ),
        (
            "try checked(5) as value\nshow value\notherwise\nend if",
            "13:1: error: this 'end if' closes a 'try' opened at 10:1",
        ),
        (
            "try checked(5) as value\nshow value",
            "11:11: error: expected 'end' to close 'try' opened at 10:1",
        ),
        (
            "otherwise",
            "10:1: error: unexpected 'otherwise'; it must follow the first part of a 'try' block",
        ),
        (
            "Otherwise:",
            "10:1: error: unexpected 'Otherwise'; it must follow the first part of a 'Try' block",
        ),
    ] {
        checked_rejected(program, expected);
    }
}

#[test]
fn rejects_failures_the_function_does_not_declare() {
    let undeclared =
        "'f' does not declare a failure; add 'or fails with TooLow' after its result type";
    checked_rejected(
        "fail with 5",
        "10:11: error: expected a record, found integer",
    );
    checked_rejected(
        "function f() returns Integer\nfail with TooLow(score: 1)\nend function",
        &format!("11:1: error: {undeclared}"),
    );
    checked_rejected(
        "function f() returns Integer\nreturn try checked(1) otherwise fail\nend function",
        &format!("11:33: error: {undeclared}"),
    );
    checked_rejected(
        "fail TooLow(score: 1)",
        "10:6: error: expected 'with' and a record after 'fail'",
    );
}

#[test]
fn rejects_a_failure_of_another_record() {
    let source = REFUSED.replace("TooLow(score: 1)", "Refused(reason: \"closed\")");
    rejected(&source, "8:15: error: expected TooLow, found Refused");
    rejected(
        &format!(
            "{REFUSED}function report() returns Integer or fails with Refused\n    return try low() otherwise fail\nend function\n"
        ),
        "11:32: error: 'low' fails with TooLow, but 'report' fails with Refused; use a 'try' block to change the failure",
    );
}

#[test]
fn rejects_malformed_signatures() {
    checked_rejected(
        "function f() returns Integer or fails with Text\nreturn 1\nend function",
        "10:44: error: expected a record name after 'fails with'",
    );
    checked_rejected(
        "function f() returns Integer or TooLow\nreturn 1\nend function",
        "10:33: error: expected 'fails with' and a record name after 'or'",
    );
    checked_rejected(
        "function f() returns Integer or fails with Missing\nreturn 1\nend function",
        "10:44: error: unknown record 'Missing'",
    );
}

#[test]
fn unknown_statements_list_try_and_fail_among_the_choices() {
    let message = compile("Student ana")
        .err()
        .expect("unknown statement")
        .to_string();
    assert!(message.contains("'try'"), "{message}");
    assert!(message.contains("'fail'"), "{message}");
}

#[test]
fn bounds_try_nesting_without_exhausting_the_stack() {
    let refused = "function refused() returns Integer or fails with TooLow\nfail with TooLow(score: 1)\nend function\n";
    let nested = |prefix: &str, opening: &str, middle: &str, closing: &str, levels: usize| {
        let opening: String = (0..levels)
            .map(|level| opening.replace('#', &level.to_string()))
            .collect();
        format!(
            "{CHECKED}{refused}{prefix}{opening}{middle}{}",
            closing.repeat(levels)
        )
    };
    for (prefix, opening, middle, closing, output) in [
        (
            "",
            "try checked(1) as n#\n",
            "show 1\n",
            "otherwise\nend try\n",
            "1\n",
        ),
        (
            "",
            "try refused() as n\notherwise\n",
            "show 1\n",
            "end try\n",
            "1\n",
        ),
        ("show ", "try checked(", "1", ") otherwise 0", "1\n"),
        ("show ", "try refused() otherwise ", "1", "", "1\n"),
    ] {
        let error = compile(&nested(prefix, opening, middle, closing, 140))
            .err()
            .expect("excessive nesting");
        assert!(error.to_string().contains("nesting"), "{error}");
        run(&nested(prefix, opening, middle, closing, 127), output, "");
    }
}
