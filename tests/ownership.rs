mod tooling;

use langible::compile;
use tooling::{Fixture, assert_output};

const VISITORS: &str = r#"function add_visitor(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end function
var visitors = ["Ana"]
"#;

fn run(source: &str, stdout: &str, stderr: &str) {
    let fixture = Fixture::new();
    fixture.write("program.ngbl", source);
    let status = i32::from(!stderr.is_empty());
    assert_output(
        fixture.invoke(&["run", "program.ngbl"]),
        status,
        stdout,
        stderr,
    );
}

fn visitors_run(program: &str, stdout: &str) {
    run(&format!("{VISITORS}{program}"), stdout, "");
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

fn visitors_rejected(program: &str, expected: &str) {
    rejected(&format!("{VISITORS}{program}"), expected);
}

#[test]
fn a_function_updates_its_callers_list() {
    visitors_run(
        "show add_visitor(change visitors, \"Ben\")\nshow visitors\n",
        "2\n[\"Ana\", \"Ben\"]\n",
    );
    run(
        r#"Function add_visitor(change visitors: List of Text, name: Text) returns Integer:
    Set visitors to visitors adding name.
    Return length of visitors.
End.
Let visitors start at ["Ana"].
Show add_visitor(
    change visitors
    , "Ben"
).
Show visitors.
"#,
        "2\n[\"Ana\", \"Ben\"]\n",
        "",
    );
}

#[test]
fn change_reaches_dictionaries_and_records() {
    run(
        r#"record Student
    name: Text
    marks: List of Integer
end record
function add_score(change scores: Dictionary of Text to Integer, name: Text, score: Integer) returns Integer
    if scores has key name
        set scores to scores changing name to score
    else
        set scores to scores adding name as score
    end if
    return lookup name in scores otherwise 0
end function
function add_mark(change student: Student, mark: Integer) returns Integer
    set marks of student to marks of student adding mark
    set name of student to "Bea"
    return length of marks of student
end function
function replace(change student: Student) returns Text
    let before = student
    set student to Student(name: "Cai", marks: marks of student removing first item)
    return name of before
end function
var scores = dictionary "Ana" to 1 end
show add_score(change scores, "Ben", 2)
show add_score(change scores, "Ana", 3)
show scores
var student = Student(name: "Ana", marks: [7])
let original = student
show add_mark(change student, 8)
show student
show replace(change student)
show student
show original
"#,
        "2\n3\n{\"Ana\" to 3, \"Ben\" to 2}\n2\nStudent(name: \"Bea\", marks: [7, 8])\nBea\nStudent(name: \"Cai\", marks: [8])\nStudent(name: \"Ana\", marks: [7])\n",
        "",
    );
}

#[test]
fn copies_stay_independent_of_a_changed_name() {
    visitors_run(
        r#"var copy = visitors
show add_visitor(change copy, "Ben")
show visitors
show copy
"#,
        "2\n[\"Ana\"]\n[\"Ana\", \"Ben\"]\n",
    );
    run(
        r#"function doubled(change numbers: List of Integer) returns List of Integer
    let before = numbers
    for each number in numbers
        set numbers to numbers adding number
    end for
    set numbers to numbers removing first item
    if length of before is 0
        return before
    end if
    return numbers
end function
var numbers = [1, 2]
var result = doubled(change numbers)
set result to result adding 9
show numbers
show result
"#,
        "[2, 1, 2]\n[2, 1, 2, 9]\n",
        "",
    );
}

#[test]
fn a_loop_keeps_its_snapshot_when_the_body_changes_its_source() {
    visitors_run(
        r#"for each name in visitors
    show add_visitor(change visitors, name)
end for
for each name in visitors
    if true
        while add_visitor(change visitors, name) < 4
            show name
        end while
    end if
end for
show visitors
"#,
        "2\nAna\n[\"Ana\", \"Ana\", \"Ana\", \"Ana\", \"Ana\"]\n",
    );
    run(
        r#"function drop_key(change scores: Dictionary of Text to Integer, name: Text) returns Integer
    set scores to scores removing name
    return 0
end function
function clear(change scores: Dictionary of Text to Integer) returns Integer
    var total = 0
    for each name, score in scores
        set total to total + score + drop_key(change scores, name)
    end for
    return total
end function
var scores = dictionary "Ana" to 1, "Ben" to 2 end
show clear(change scores)
show scores
"#,
        "3\n{}\n",
        "",
    );
}

#[test]
fn a_change_parameter_can_be_passed_on() {
    visitors_run(
        r#"function add_twice(change visitors: List of Text, name: Text) returns Integer
    let first = add_visitor(change visitors, name)
    return first + add_visitor(change visitors, name)
end function
function fill(change visitors: List of Text, limit: Integer) returns Integer
    if length of visitors >= limit
        return 0
    end if
    set visitors to visitors adding "x"
    return 1 + fill(change visitors, limit)
end function
show add_twice(change visitors, "Ben")
show fill(change visitors, 5)
show visitors
"#,
        "5\n2\n[\"Ana\", \"Ben\", \"Ben\", \"x\", \"x\"]\n",
    );
}

#[test]
fn change_works_in_every_kind_of_expression() {
    visitors_run(
        r#"var others = empty List of Text
var total = 1
set total to total + add_visitor(change visitors, "Cai")
show total
if add_visitor(change visitors, "Dee") is 3 and add_visitor(change others, "x") > 0
    show "both"
end if
"#,
        "3\nboth\n",
    );
    visitors_run(
        r#"repeat add_visitor(change visitors, "Ben") times
    show "round"
end repeat
if false and add_visitor(change visitors, "never") > 0
    show "unreachable"
end if
let scores = dictionary "Ana" to 1 end
show lookup "Ana" in scores otherwise add_visitor(change visitors, "never")
show lookup "Zed" in scores otherwise add_visitor(change visitors, "Zed")
show [add_visitor(change visitors, "Eve")]
for each count in [add_visitor(change visitors, "Fay")]
    show count
end for
show visitors
"#,
        "round\nround\n1\n3\n[4]\n5\n[\"Ana\", \"Ben\", \"Zed\", \"Eve\", \"Fay\"]\n",
    );
}

#[test]
fn a_name_can_be_replaced_by_the_result_of_a_call_that_changes_it() {
    run(
        r#"function cleared(change names: List of Text) returns List of Text
    let before = names
    set names to empty List of Text
    return before adding "last"
end function
function nested(change names: List of Text) returns List of Text
    set names to cleared(change names)
    return names
end function
var names = ["Ana"]
set names to cleared(change names)
show names
show nested(change names)
"#,
        "[\"Ana\", \"last\"]\n[\"Ana\", \"last\", \"last\"]\n",
        "",
    );
}

const ADMIT: &str = r#"record TooMany
    limit: Integer
end record
function admit(change visitors: List of Text, name: Text) returns Integer or fails with TooMany
    set visitors to visitors adding name
    if length of visitors > 2
        fail with TooMany(limit: 2)
    end if
    return length of visitors
end function
"#;

#[test]
fn changes_made_before_a_failure_stay() {
    run(
        &format!(
            r#"{ADMIT}var visitors = ["Ana", "Ben"]
try admit(change visitors, "Cai") as total
    show total
otherwise
    show visitors
end try
var total = 0
set total to try admit(change visitors, "Dee") otherwise 9
show total
show visitors
set total to try admit(change visitors, "Eve") otherwise fail
"#
        ),
        "[\"Ana\", \"Ben\", \"Cai\"]\n9\n[\"Ana\", \"Ben\", \"Cai\", \"Dee\"]\n",
        "runtime error at 21:14: unhandled failure: TooMany(limit: 2)\n",
    );
    run(
        &format!(
            r#"{ADMIT}function admit_all(change visitors: List of Text) returns Integer or fails with TooMany
    let first = try admit(change visitors, "x") otherwise fail
    let second = try admit(change visitors, "y") otherwise fail
    return second
end function
var visitors = ["Ana"]
try admit_all(change visitors) as total
    show total
otherwise as problem
    show limit of problem
    show visitors
end try
"#
        ),
        "2\n[\"Ana\", \"x\", \"y\"]\n",
        "",
    );
}

#[test]
fn a_runtime_error_inside_a_changing_call_stops_the_program() {
    run(
        r#"function take(change numbers: List of Integer) returns Integer
    set numbers to numbers removing first item
    return first item in numbers
end function
var numbers = [1, 2]
show take(change numbers)
show take(change numbers)
"#,
        "2\n",
        "runtime error at 3:12: cannot read the first item of an empty list\n",
    );
}

#[test]
fn marks_belong_to_the_signature_of_a_used_function() {
    let fixture = Fixture::new();
    fixture.write(
        "visitors.ngbl",
        "function add_visitor(change visitors: List of Text, name: Text) returns Integer\n    set visitors to visitors adding name\n    return quotient(6, 3 - length of visitors)\nend function\n",
    );
    fixture.write(
        "main.ngbl",
        "use add_visitor from \"visitors.ngbl\"\nvar visitors = [\"Ana\"]\nshow add_visitor(change visitors, \"Ben\")\nshow visitors\nshow add_visitor(change visitors, \"Cai\")\n",
    );
    assert_output(
        fixture.invoke(&["run", "main.ngbl"]),
        1,
        "6\n[\"Ana\", \"Ben\"]\n",
        "runtime error in visitors.ngbl at 3:12: division by zero\n",
    );
    fixture.write(
        "main.ngbl",
        "use add_visitor from \"visitors.ngbl\"\nvar visitors = [\"Ana\"]\nshow add_visitor(visitors, \"Ben\")\n",
    );
    assert_output(
        fixture.invoke(&["check", "main.ngbl"]),
        1,
        "",
        "main.ngbl:3:18: error: 'add_visitor' changes 'visitors'; write 'change visitors'\n",
    );
}

#[test]
fn argument_marks_must_match_parameter_marks() {
    visitors_rejected(
        "show add_visitor(visitors, \"Ben\")\n",
        "6:18: error: 'add_visitor' changes 'visitors'; write 'change visitors'",
    );
    visitors_rejected(
        "function count(names: List of Text) returns Integer\n    return length of names\nend function\nshow count(change visitors)\n",
        "9:12: error: 'count' does not change this argument; remove 'change'",
    );
    visitors_rejected(
        "show quotient(change visitors, 1)\n",
        "6:15: error: 'quotient' does not change this argument; remove 'change'",
    );
    visitors_rejected(
        "show add_visitor(change visitors, 5)\n",
        "6:35: error: expected text, found integer",
    );
    visitors_rejected(
        "var scores = [1]\nshow add_visitor(change scores, \"Ben\")\n",
        "7:25: error: expected text list, found integer list",
    );
}

#[test]
fn change_needs_a_name_that_can_be_updated() {
    visitors_rejected(
        "let guests = [\"Ana\"]\nshow add_visitor(change guests, \"Ben\")\n",
        "7:25: error: cannot change immutable binding 'guests'; declare it with 'var' or 'Let ... start at' to allow updates",
    );
    visitors_rejected(
        "show add_visitor(change missing, \"Ben\")\n",
        "6:25: error: unknown name 'missing'",
    );
    rejected(
        "function clear(change scores: Dictionary of Text to Integer) returns Integer\n    return 0\nend function\nread scores from file \"scores.txt\" as Dictionary of Text to Integer\nshow clear(change scores)\n",
        "5:19: error: cannot change immutable binding 'scores'; declare it with 'var' or 'Let ... start at' to allow updates",
    );
    visitors_rejected(
        "function greet(visitors: List of Text) returns Integer\n    return add_visitor(change visitors, \"Ben\")\nend function\n",
        "7:31: error: cannot change 'visitors'; it was only lent for looking, so declare the parameter as 'change visitors: List of Text'",
    );
    let needs_name =
        "error: 'change' needs the name of a 'var' binding; store the value with 'var' first";
    for argument in [
        "change [\"Ana\"]",
        "change \"Ana\"",
        "change 5",
        "change visitors adding \"Ben\"",
        "change length of visitors",
        "change add_visitor(visitors)",
        "[\"Ana\"]",
        "visitors adding \"Ben\"",
        "empty List of Text",
    ] {
        let position = if argument == "visitors adding \"Ben\"" {
            "6:27"
        } else {
            "6:18"
        };
        visitors_rejected(
            &format!("show add_visitor({argument}, \"Ben\")\n"),
            &format!("{position}: {needs_name}"),
        );
    }
}

#[test]
fn change_is_for_values_that_can_be_updated_in_place() {
    for (value, plural) in [("5", "integer"), ("\"x\"", "text"), ("true", "boolean")] {
        visitors_rejected(
            &format!("var total = {value}\nshow add_visitor(change total, \"Ben\")\n"),
            &format!(
                "7:18: error: 'change' is not used for {plural} values; return the new value instead"
            ),
        );
    }
    rejected(
        "function add(amount: Integer, change total: Integer) returns Integer\n    return total\nend function\n",
        "1:31: error: 'change' is not used for integer values; return the new value instead",
    );
}

#[test]
fn a_changed_name_appears_once_in_an_expression() {
    let twice = "error: 'visitors' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first";
    for (program, position) in [
        (
            "show add_visitor(change visitors, first item in visitors)",
            "6:49",
        ),
        (
            "show length of visitors + add_visitor(change visitors, \"x\")",
            "6:46",
        ),
        (
            "show add_visitor(change visitors, \"x\") + add_visitor(change visitors, \"y\")",
            "6:61",
        ),
        (
            "if add_visitor(change visitors, \"x\") > length of visitors\nend",
            "6:50",
        ),
        (
            "while add_visitor(change visitors, \"x\") > length of visitors\nend",
            "6:53",
        ),
        (
            "repeat add_visitor(change visitors, \"x\") + length of visitors times\nend",
            "6:54",
        ),
        (
            "for each n in [add_visitor(change visitors, \"x\"), length of visitors]\nend",
            "6:61",
        ),
        (
            "let n = from n in [add_visitor(change visitors, \"x\")]\n    take length of visitors\nend",
            "7:20",
        ),
    ] {
        visitors_rejected(&format!("{program}\n"), &format!("{position}: {twice}"));
    }
    rejected(
        r#"function add_total(change totals: List of Integer, amount: Integer) returns Integer
    set totals to totals adding amount
    return amount
end function
var totals = [1]
set totals to totals adding add_total(change totals, 1)
"#,
        "6:46: error: 'totals' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first",
    );
    rejected(
        &format!(
            "{ADMIT}var visitors = [\"Ana\"]\nshow try admit(change visitors, \"x\") otherwise length of visitors\n"
        ),
        "12:58: error: 'visitors' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first",
    );
    rejected(
        &format!(
            "{ADMIT}var visitors = [\"Ana\"]\ntry admit(change visitors, first item in visitors) as n\notherwise\nend\n"
        ),
        "12:42: error: 'visitors' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first",
    );
    rejected(
        &format!(
            "{ADMIT}function g(change visitors: List of Text) returns Integer or fails with TooMany\n    fail with TooMany(limit: length of visitors + try admit(change visitors, \"x\") otherwise 0)\nend\n"
        ),
        "12:68: error: 'visitors' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first",
    );
}

#[test]
fn collection_stages_cannot_change_a_value() {
    let stage = "error: a collection stage cannot change or give away a value; do it before the 'from' block";
    for (program, position) in [
        ("keep where add_visitor(change visitors, \"x\") > n", "7:28"),
        (
            "transform each n + add_visitor(change visitors, \"x\")",
            "7:36",
        ),
        ("take add_visitor(change visitors, \"x\")", "7:22"),
        (
            "transform each last item in (from m in [n]\n        transform each m\n        take 1 + add_visitor(change visitors, \"x\")\n    end)",
            "9:30",
        ),
    ] {
        visitors_rejected(
            &format!("show from n in [1]\n    {program}\nend\n"),
            &format!("{position}: {stage}"),
        );
    }
    visitors_run(
        "show from n in [add_visitor(change visitors, \"x\")]\n    transform each n + 1\nend\nshow visitors\n",
        "[3]\n[\"Ana\", \"x\"]\n",
    );
}

#[test]
fn change_stays_available_as_a_name() {
    run(
        r#"function change(amount: Integer) returns Integer
    return amount
end function
function add(change numbers: List of Integer, amount: Integer) returns Integer
    set numbers to numbers adding amount
    return change(amount)
end function
show change(2)
var numbers = [1]
show add(change numbers, change(-3))
show numbers
"#,
        "2\n-3\n[1, -3]\n",
        "",
    );
    run(
        r#"function add(change change: List of Integer, amount: Integer) returns Integer
    set change to change adding amount
    return amount
end function
function count(change: List of Integer) returns Integer
    return length of change
end function
var change = [1]
show add(change change, 5)
show count(change)
"#,
        "5\n2\n",
        "",
    );
    run(
        r#"function f(n: Integer) returns Integer
    return n
end function
function g(yes: Boolean) returns Boolean
    return yes
end function
function h(names: List of Integer) returns Integer
    return length of names
end function
record Coin
    change: Integer
end record
let coin = Coin(change: 4)
if true
    let change = 7
    show f(change)
    show f(change - 1)
    show f(change -1)
    show f((change))
    show g(change is 7)
    show f(
        change
    )
end if
if true
    var change = [7]
    show h(change adding 1)
    show h(change removing last item)
end if
show f(change of coin)
"#,
        "7\n6\n6\n7\ntrue\n7\n2\n0\n4\n",
        "",
    );
}
