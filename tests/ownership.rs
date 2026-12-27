mod tooling;

use std::fs;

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

const TICKETS: &str = r#"resource record Ticket
    owner: Text
end record
function label(ticket: Ticket) returns Text
    return owner of ticket
end function
function rename(change ticket: Ticket, name: Text) returns Boolean
    set owner of ticket to name
    return true
end function
function redeem(give ticket: Ticket) returns Text
    return owner of ticket
end function
"#;
const TICKET: &str = "var ticket = Ticket(owner: \"Ana\")\n";

fn tickets_run(program: &str, stdout: &str) {
    run(&format!("{TICKETS}{TICKET}{program}"), stdout, "");
}

fn place_of(marker: char, source: &str) -> Option<String> {
    let before = &source[..source.find(marker)?];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    let column = before[start..]
        .chars()
        .filter(|c| !matches!(c, '@' | '~'))
        .count()
        + 1;
    Some(format!("{line}:{column}"))
}

fn rejected_at_mark(source: &str, message: &str) {
    let place = place_of('@', source).expect("the program marks the rejected place with '@'");
    let earlier = place_of('~', source).unwrap_or_default();
    rejected(
        &source.replace(['@', '~'], ""),
        &format!("{place}: error: {}", message.replace("L:C", &earlier)),
    );
}

fn ticket_rejected(program: &str, message: &str) {
    rejected_at_mark(&format!("{TICKETS}{TICKET}{program}"), message);
}

#[test]
fn the_ticket_example_runs_in_both_forms() {
    tickets_run(
        "show label(ticket)\nlet renamed = rename(change ticket, \"Ben\")\nshow redeem(give ticket)\n",
        "Ana\nBen\n",
    );
    run(
        r#"Resource record Ticket:
    owner: Text
End.
Function redeem(give ticket: Ticket) returns Text:
    Return owner of ticket.
End.
Let ticket start at Ticket(owner: "Ana").
Let seen be look ticket.
Show owner of seen.
Let other be give ticket.
Set ticket to give other.
Show redeem(give ticket).
Set ticket to Ticket(owner: "Cai").
Release ticket.
"#,
        "Ana\nAna\n",
        "",
    );
}

#[test]
fn looking_at_a_resource_leaves_it_with_its_owner() {
    tickets_run(
        "show label(ticket)\nshow label(ticket)\nshow ticket\nshow label(ticket)\nset owner of ticket to \"Ben\"\nshow label(ticket)\nshow rename(change ticket, \"Cai\")\nshow label(ticket)\nshow owner of ticket\n",
        "Ana\nAna\nTicket(owner: \"Ana\")\nAna\nBen\ntrue\nCai\nCai\n",
    );
}

#[test]
fn a_resource_moves_between_names_and_functions() {
    tickets_run(
        "let second = give ticket\nshow label(second)\nset ticket to give second\nshow label(ticket)\n",
        "Ana\nAna\n",
    );
    tickets_run(
        r#"function make(name: Text) returns Ticket
    let made = Ticket(owner: name)
    return made
end function
function renew(give ticket: Ticket) returns Ticket
    return Ticket(owner: owner of ticket)
end function
function same(give ticket: Ticket) returns Ticket
    return ticket
end function
let made = make("Ben")
show label(made)
set ticket to renew(give ticket)
show label(ticket)
set ticket to same(give ticket)
show label(same(renew(give ticket)))
show redeem(make("Cai"))
show label(Ticket(owner: "Dee"))
show owner of (make("Eve"))
show make("Fay")
"#,
        "Ben\nAna\nAna\nCai\nDee\nEve\nTicket(owner: \"Fay\")\n",
    );
}

#[test]
fn a_name_can_be_used_until_it_is_given_away_on_that_path() {
    tickets_run(
        "let ready = true\nif ready\n    show redeem(give ticket)\nelse\n    show redeem(give ticket)\nend if\n",
        "Ana\n",
    );
    tickets_run(
        r#"function pick(give ticket: Ticket, ready: Boolean) returns Text
    if ready
        return redeem(give ticket)
    end if
    return label(ticket)
end function
show pick(give ticket, true)
show pick(Ticket(owner: "Ben"), false)
var round = 0
set ticket to Ticket(owner: "Cai")
while round < 2
    show redeem(give ticket)
    set round to round + 1
    set ticket to Ticket(owner: "Dee")
end while
show redeem(give ticket)
set ticket to Ticket(owner: "Eve")
show label(ticket)
if false
    release ticket
    set ticket to Ticket(owner: "Fay")
end if
show label(ticket)
release ticket
"#,
        "Ana\nBen\nCai\nDee\nDee\nEve\nEve\n",
    );
}

#[test]
fn a_view_lasts_until_the_last_line_that_can_use_it() {
    tickets_run(
        "let seen = look ticket\nshow label(seen)\nlet used = redeem(give ticket)\nshow used\n",
        "Ana\nAna\n",
    );
    tickets_run(
        r#"let seen = look ticket
let again = look seen
show owner of again
show again
show rename(change ticket, "Ben")
repeat 2 times
    let inner = look ticket
    show label(inner)
    set ticket to Ticket(owner: "Cai")
end repeat
let last = look ticket
show label(last)
release ticket
"#,
        "Ana\nTicket(owner: \"Ana\")\ntrue\nBen\nCai\nCai\n",
    );
    tickets_run(
        r#"function views(ticket: Ticket, change other: Ticket, give own: Ticket) returns Text
    let first = look ticket
    let second = look other
    let third = look own
    let names = [owner of first, owner of second, owner of third]
    set other to Ticket(owner: "Ben")
    let changed = look other
    if label(changed) is "Ben"
        return redeem(give own)
    end if
    return first item in names
end function
var other = Ticket(owner: "Cai")
show views(ticket, change other, Ticket(owner: "Dee"))
show label(other)
"#,
        "Dee\nBen\n",
    );
}

#[test]
fn a_changed_resource_keeps_its_changes_after_a_failure() {
    run(
        &format!(
            r#"{TICKETS}record Late
    day: Integer
end record
function board(change ticket: Ticket, give pass: Ticket, day: Integer) returns Ticket or fails with Late
    set owner of ticket to owner of pass
    if day > 3
        fail with Late(day: day)
    end if
    return Ticket(owner: "Seat")
end function
{TICKET}try board(change ticket, Ticket(owner: "Ben"), 2) as seat
    show redeem(give seat)
otherwise
    show "late"
end try
let pass = Ticket(owner: "Cai")
try board(change ticket, give pass, 4) as seat
    show label(seat)
otherwise as problem
    show day of problem
    show label(ticket)
end try
let spare = try board(change ticket, Ticket(owner: "Dee"), 5) otherwise Ticket(owner: "Spare")
show label(spare)
show label(ticket)
let seat = try board(change ticket, give spare, 6) otherwise fail
"#
        ),
        "Seat\n4\nCai\nSpare\nDee\n",
        "runtime error at 40:12: unhandled failure: Late(day: 6)\n",
    );
}

#[test]
fn a_resource_that_was_given_away_cannot_be_used() {
    let given = "'ticket' was given away at L:C and cannot be used again; use it before that line";
    for program in [
        "show redeem(give ~ticket)\nshow label(@ticket)\n",
        "show redeem(give ~ticket)\nshow redeem(give @ticket)\n",
        "show redeem(give ~ticket)\nshow rename(change @ticket, \"Ben\")\n",
        "show redeem(give ~ticket)\nset owner of @ticket to \"Ben\"\n",
        "show redeem(give ~ticket)\nlet seen = look @ticket\n",
        "show redeem(give ~ticket)\nrelease @ticket\n",
        "let other = give ~ticket\nshow @ticket\n",
        "let other = give ~ticket\nshow owner of @ticket\n",
        "if true\n    show redeem(give ~ticket)\nelse\n    show redeem(give ticket)\nend\nshow label(@ticket)\n",
    ] {
        ticket_rejected(program, given);
    }
    for program in [
        "release ~ticket\nshow label(@ticket)\n",
        "release ~ticket\nrelease @ticket\n",
    ] {
        ticket_rejected(
            program,
            "'ticket' was released at L:C; use it before that line",
        );
    }
    rejected_at_mark(
        &format!(
            "{TICKETS}function f(give ticket: Ticket) returns Ticket\n    let used = redeem(give ~ticket)\n    return @ticket\nend function\n"
        ),
        given,
    );
}

#[test]
fn a_resource_given_away_on_some_path_cannot_be_used_after_it() {
    let given =
        "'ticket' may have been given away at L:C; use it only in the branches that keep it";
    for program in [
        "let ready = true\nif ready\n    show redeem(give ~ticket)\nend\nshow label(@ticket)\n",
        "if true\n    show 1\nelse if false\n    show redeem(give ~ticket)\nend\nshow label(@ticket)\n",
        "if false and redeem(give ~ticket) is \"Ana\"\n    show 1\nend\nshow label(@ticket)\n",
        "if false or redeem(give ~ticket) is \"Ana\"\n    show 1\nend\nshow label(@ticket)\n",
        "let scores = dictionary 1 to \"x\" end\nshow lookup 1 in scores otherwise redeem(give ~ticket)\nshow label(@ticket)\n",
    ] {
        ticket_rejected(program, given);
    }
    ticket_rejected(
        "if true\n    release ~ticket\nend\nshow label(@ticket)\n",
        "'ticket' may have been released at L:C; use it only in the branches that keep it",
    );
    let failing = "record Late\n    day: Integer\nend record\nfunction day(n: Integer) returns Text or fails with Late\n    fail with Late(day: n)\nend function\nfunction board(give ticket: Ticket) returns Text or fails with Late\n    fail with Late(day: 1)\nend function\n";
    for (program, message) in [
        (
            "show try day(1) otherwise redeem(give ~ticket)\nshow label(@ticket)\n",
            given,
        ),
        (
            "try day(1) as name\n    show name\notherwise\n    show redeem(give ~ticket)\nend\nshow label(@ticket)\n",
            given,
        ),
        (
            "show try board(give ~ticket) otherwise \"x\"\nshow label(@ticket)\n",
            "'ticket' was given away at L:C and cannot be used again; use it before that line",
        ),
        (
            "try board(give ~ticket) as name\n    show name\notherwise\n    show label(@ticket)\nend\n",
            "'ticket' was given away at L:C and cannot be used again; use it before that line",
        ),
    ] {
        ticket_rejected(&format!("{failing}{program}"), message);
    }
}

#[test]
fn a_loop_cannot_give_away_what_the_next_round_needs() {
    let given = "'ticket' is given away inside a loop, so the next round would not have it; 'set' a new value before the round ends";
    for program in [
        "repeat 2 times\n    show redeem(give @ticket)\nend\n",
        "while true\n    show redeem(give @ticket)\nend\n",
        "while redeem(give @ticket) is \"Ana\"\n    show 1\nend\n",
        "for each n in [1, 2]\n    if n is 2\n        show redeem(give @ticket)\n    end\nend\n",
        "repeat 2 times\n    repeat 2 times\n        show 1\n    end\n    let other = give @ticket\nend\n",
        "repeat 2 times\n    show redeem(give @ticket)\n    if false\n        set ticket to Ticket(owner: \"x\")\n    end\nend\n",
    ] {
        ticket_rejected(program, given);
    }
    ticket_rejected(
        "repeat 2 times\n    release @ticket\nend\n",
        "'ticket' is released inside a loop, so the next round would not have it; 'set' a new value before the round ends",
    );
    tickets_run(
        r#"function first(give ticket: Ticket) returns Text
    repeat 2 times
        if true
            return redeem(give ticket)
        end if
    end repeat
    return "none"
end function
repeat 2 times
    let inside = Ticket(owner: "In")
    show redeem(give inside)
end repeat
show first(give ticket)
"#,
        "In\nIn\nAna\n",
    );
}

#[test]
fn a_resource_is_never_copied() {
    let copied = "cannot copy 'ticket'; a Ticket has one owner, so write 'give ticket' to hand it over or 'look ticket' to look at it";
    ticket_rejected("let second = @ticket\n", copied);
    ticket_rejected("let second = (@ticket)\n", copied);
    ticket_rejected(
        "var second = Ticket(owner: \"x\")\nset second to @ticket\n",
        copied,
    );
    ticket_rejected(
        "let seen = look ticket\nlet other = @seen\n",
        "cannot copy 'seen'; it only looks at 'ticket', so write 'look seen'",
    );
    ticket_rejected(
        "record Late\n    day: Integer\nend record\nfunction f() returns Ticket or fails with Late\n    fail with Late(day: 1)\nend function\nlet x = try f() otherwise @ticket\n",
        "a fallback cannot hand over 'ticket'; use a 'try' block instead",
    );
    ticket_rejected(
        "show ticket @is ticket\n",
        "cannot compare Ticket with Ticket; 'is' compares integers, text, or Booleans",
    );
}

#[test]
fn a_resource_has_its_own_name_and_no_other_place() {
    let list = "a list cannot hold a Ticket; keep each Ticket in its own name";
    let dictionary = "a dictionary cannot hold a Ticket; keep each Ticket in its own name";
    ticket_rejected("let all = [@ticket]\n", list);
    ticket_rejected("let all = [@Ticket(owner: \"x\")]\n", list);
    ticket_rejected("let all = dictionary 1 to @ticket end\n", dictionary);
    ticket_rejected("let all = empty List of @Ticket\n", list);
    ticket_rejected(
        "let all = empty Dictionary of Text to @Ticket\n",
        dictionary,
    );
    ticket_rejected(
        "let all = empty Dictionary of Text to List of @Ticket\n",
        list,
    );
    ticket_rejected(
        "function f(all: List of @Ticket) returns Integer\n    return 1\nend function\n",
        list,
    );
    ticket_rejected(
        "function f() returns Dictionary of Integer to @Ticket\n    return empty Dictionary of Integer to Ticket\nend function\n",
        dictionary,
    );
    ticket_rejected(
        "function f() returns Integer or fails with @Ticket\n    fail with Ticket(owner: \"x\")\nend function\n",
        "a function cannot fail with a Ticket; a failure is copied, so use a plain record",
    );
    ticket_rejected(
        "fail with @ticket\n",
        "cannot fail with a Ticket; a failure is copied, so use a plain record",
    );
    rejected_at_mark(
        "function f(all: List of @Ticket) returns Integer\n    return 1\nend function\nresource record Ticket\n    owner: Text\nend record\n",
        list,
    );
}

#[test]
fn give_and_change_must_match_the_parameter() {
    let takes = "'redeem' takes ownership of 'ticket'; write 'give ticket'";
    let changes = "'rename' changes 'ticket'; write 'change ticket'";
    ticket_rejected("show redeem(@ticket)\n", takes);
    ticket_rejected("show redeem(@change ticket)\n", takes);
    ticket_rejected("show rename(@ticket, \"x\")\n", changes);
    ticket_rejected("show rename(@give ticket, \"x\")\n", changes);
    ticket_rejected(
        "show label(@give ticket)\n",
        "'label' only looks at this argument; remove 'give'",
    );
    ticket_rejected(
        "show label(@change ticket)\n",
        "'label' does not change this argument; remove 'change'",
    );
    ticket_rejected(
        "show remainder(@give ticket, 1)\n",
        "'remainder' only looks at this argument; remove 'give'",
    );
    ticket_rejected(
        "show rename(@Ticket(owner: \"x\"), \"y\")\n",
        "'change' needs the name of a 'var' binding; store the value with 'var' first",
    );
    for argument in ["Ticket(owner: \"x\")", "5", "[1]", "owner of ticket"] {
        ticket_rejected(
            &format!("show redeem(@give {argument})\n"),
            "'give' needs the name of a resource; a new value needs no 'give'",
        );
    }
    ticket_rejected(
        "let other = @give Ticket(owner: \"x\")\n",
        "'give' needs the name of a resource; a new value needs no 'give'",
    );
}

#[test]
fn give_look_and_release_are_only_for_resources() {
    for (value, copied) in [
        ("[\"Ana\"]", "a text list"),
        ("5", "an integer"),
        ("\"x\"", "a text"),
        (
            "dictionary 1 to 2 end",
            "a Dictionary of Integer to Integer",
        ),
        ("Order(id: 1)", "an Order"),
    ] {
        let start = format!("record Order\n    id: Integer\nend record\nvar other = {value}\n");
        ticket_rejected(
            &format!("{start}show redeem(@give other)\n"),
            &format!("'give' is only for resources; {copied} is copied, so remove 'give'"),
        );
        ticket_rejected(
            &format!("{start}let moved = @give other\n"),
            &format!("'give' is only for resources; {copied} is copied, so remove 'give'"),
        );
        ticket_rejected(
            &format!("{start}let seen = @look other\n"),
            &format!("'look' is only for resources; {copied} is copied, so remove 'look'"),
        );
        ticket_rejected(
            &format!("{start}release @other\n"),
            &format!("'release' is only for resources; {copied} is copied, so remove this line"),
        );
    }
    ticket_rejected(
        "function f(@give n: Integer) returns Integer\n    return n\nend function\n",
        "'give' is only for resources; an integer is copied, so remove 'give'",
    );
}

#[test]
fn a_lent_resource_goes_back_to_its_owner() {
    let lent =
        "it was only lent to this function, so declare the parameter as 'give ticket: Ticket'";
    for mark in ["", "change "] {
        for (body, action) in [
            ("let x = redeem(give @ticket)", "give away"),
            ("let x = give @ticket", "give away"),
            ("release @ticket", "release"),
            ("return @ticket", "return"),
        ] {
            ticket_rejected(
                &format!(
                    "function f({mark}ticket: Ticket) returns Ticket\n    {body}\n    return Ticket(owner: \"x\")\nend function\n"
                ),
                &format!("cannot {action} 'ticket'; {lent}"),
            );
        }
    }
    ticket_rejected(
        "function f(ticket: Ticket) returns Boolean\n    return rename(change @ticket, \"x\")\nend function\n",
        "cannot change 'ticket'; it was only lent for looking, so declare the parameter as 'change ticket: Ticket'",
    );
    ticket_rejected(
        "function f(give ticket: Ticket) returns Boolean\n    return rename(change @ticket, \"x\")\nend function\n",
        "cannot change immutable binding 'ticket'; declare it with 'var' or 'Let ... start at' to allow updates",
    );
}

#[test]
fn an_owner_waits_for_its_views() {
    let waiting = |action| {
        format!(
            "cannot {action} 'ticket' while 'seen' is looking at it; use 'seen' for the last time before this line"
        )
    };
    for (line, action) in [
        ("show rename(change @ticket, \"Ben\")", "change"),
        ("set owner of @ticket to \"Ben\"", "change"),
        ("show redeem(give @ticket)", "give away"),
        ("let other = give @ticket", "give away"),
        ("release @ticket", "release"),
        ("set @ticket to Ticket(owner: \"Cai\")", "replace"),
    ] {
        ticket_rejected(
            &format!("let seen = look ticket\n{line}\nshow label(seen)\n"),
            &waiting(action),
        );
        ticket_rejected(
            &format!(
                "let first = look ticket\nlet seen = look first\n{line}\nif false\n    show owner of seen\nend\n"
            ),
            &waiting(action),
        );
    }
    for (program, action) in [
        (
            "let seen = look ticket\nrepeat 2 times\n    show label(seen)\n    set @ticket to Ticket(owner: \"x\")\nend\n",
            "replace",
        ),
        (
            "let seen = look ticket\nshow rename(change @ticket, label(seen))\n",
            "change",
        ),
        (
            "let seen = look ticket\nset @ticket to Ticket(owner: owner of seen)\n",
            "replace",
        ),
        (
            "let seen = look ticket\nif label(seen) is redeem(give @ticket)\n    show 1\nend\n",
            "give away",
        ),
    ] {
        ticket_rejected(program, &waiting(action));
    }
}

#[test]
fn a_view_only_looks() {
    let look = "let seen = look ticket\n";
    for (line, message) in [
        (
            "show redeem(give @seen)",
            "cannot give away 'seen'; it only looks at 'ticket', so write 'give ticket'",
        ),
        (
            "show redeem(@seen)",
            "cannot give away 'seen'; it only looks at 'ticket', so write 'give ticket'",
        ),
        (
            "let again = look seen\nlet other = give @again",
            "cannot give away 'again'; it only looks at 'ticket', so write 'give ticket'",
        ),
        (
            "show rename(change @seen, \"x\")",
            "cannot change 'seen'; it only looks at 'ticket', so change 'ticket' instead",
        ),
        (
            "show rename(@seen, \"x\")",
            "cannot change 'seen'; it only looks at 'ticket', so change 'ticket' instead",
        ),
        (
            "set owner of @seen to \"x\"",
            "cannot change 'seen'; it only looks at 'ticket', so change 'ticket' instead",
        ),
        (
            "set @seen to Ticket(owner: \"x\")",
            "cannot change 'seen'; it only looks at 'ticket', so change 'ticket' instead",
        ),
        (
            "release @seen",
            "cannot release 'seen'; it only looks at 'ticket', so write 'release ticket'",
        ),
        (
            "var @other = look ticket",
            "a view cannot be updated; declare 'other' with 'let'",
        ),
        (
            "set ticket to @look seen",
            "a view cannot be stored with 'set'; declare it with 'let'",
        ),
        (
            "let other = @look Ticket(owner: \"Ana\")",
            "'look' needs the name of a resource; store the value with 'let' first",
        ),
    ] {
        ticket_rejected(&format!("{look}{line}\n"), message);
    }
}

#[test]
fn a_view_cannot_be_returned() {
    ticket_rejected(
        "function f() returns Ticket\n    let ticket = Ticket(owner: \"x\")\n    let seen = look ticket\n    return @seen\nend function\n",
        "cannot return 'seen'; it only looks at 'ticket', which is released when this function ends, so return 'ticket' instead",
    );
    ticket_rejected(
        "function f(give ticket: Ticket) returns Ticket\n    let seen = look ticket\n    let again = look seen\n    return @again\nend function\n",
        "cannot return 'again'; it only looks at 'ticket', which is released when this function ends, so return 'ticket' instead",
    );
    for mark in ["", "change "] {
        ticket_rejected(
            &format!(
                "function f({mark}ticket: Ticket) returns Ticket\n    let seen = look ticket\n    return @seen\nend function\n"
            ),
            "cannot return 'seen'; it only looks at 'ticket', so declare the parameter as 'give ticket: Ticket' and return 'ticket'",
        );
    }
}

#[test]
fn a_given_name_appears_once_in_an_expression() {
    let twice = "'ticket' is being given away here, so it cannot be used again in the same expression; store what you need with 'let' first";
    let both = "function both(give first: Ticket, second: Ticket) returns Text\n    return owner of second\nend function\n";
    ticket_rejected(&format!("{both}show both(give ticket, @ticket)\n"), twice);
    ticket_rejected("show [label(ticket), redeem(give @ticket)]\n", twice);
    let stage =
        "a collection stage cannot change or give away a value; do it before the 'from' block";
    ticket_rejected(
        "show from n in [1]\n    keep where redeem(@give ticket) is \"x\"\nend\n",
        stage,
    );
}

#[test]
fn the_first_ownership_error_of_a_file_is_reported_after_other_errors() {
    ticket_rejected(
        "release ~ticket\nshow label(@ticket)\nfunction f(give ticket: Ticket) returns Text\n    release ticket\n    return label(ticket)\nend function\n",
        "'ticket' was released at L:C; use it before that line",
    );
    ticket_rejected(
        "release ticket\nshow label(ticket)\nshow @missing\n",
        "unknown name 'missing'",
    );
    ticket_rejected(
        "function f(give ticket: Ticket) returns Text\n    release ~ticket\n    return label(@ticket)\nend function\nrelease ticket\nshow label(ticket)\n",
        "'ticket' was released at L:C; use it before that line",
    );
}

#[test]
fn resource_words_stay_available_as_names() {
    run(
        r#"function give(amount: Integer) returns Integer
    return amount
end function
function look(release: Integer) returns Integer
    return give(release)
end function
let resource = 2
show give(resource)
show look(resource)
if true
    let release = give(3)
    show give(release)
end if
"#,
        "2\n2\n3\n",
        "",
    );
    run(
        r#"function f(n: Integer) returns Integer
    return n
end function
function g(give: Integer) returns Integer
    return give
end function
record Bag
    give: Integer
    look: Integer
end record
var give = 1
var look = 2
let release = give
let resource = look
set give to look
set look to release
show f(give)
show f(give - 1)
show f((give))
show give is 2
show g(give)
let bag = Bag(give: give, look: look)
show give of bag
"#,
        "2\n1\n2\ntrue\n2\n2\n",
        "",
    );
}

#[test]
fn a_resource_crosses_files() {
    let fixture = Fixture::new();
    fixture.write("tickets.ngbl", TICKETS);
    fixture.write(
        "main.ngbl",
        format!(
            "use Ticket, label, rename, redeem from \"tickets.ngbl\"\n{TICKET}show rename(change ticket, \"Ben\")\nlet seen = look ticket\nshow label(seen)\nshow redeem(give ticket)\n"
        ),
    );
    assert_output(
        fixture.invoke(&["run", "main.ngbl"]),
        0,
        "true\nBen\nBen\n",
        "",
    );
    fixture.write(
        "main.ngbl",
        format!(
            "use Ticket, label, redeem from \"tickets.ngbl\"\n{TICKET}show redeem(give ticket)\nshow label(ticket)\n"
        ),
    );
    assert_output(
        fixture.invoke(&["check", "main.ngbl"]),
        1,
        "",
        "main.ngbl:4:12: error: 'ticket' was given away at 3:18 and cannot be used again; use it before that line\n",
    );
    fixture.write(
        "main.ngbl",
        "use Ticket from \"tickets.ngbl\"\nlet all = empty List of Ticket\n",
    );
    assert_output(
        fixture.invoke(&["check", "main.ngbl"]),
        1,
        "",
        "main.ngbl:2:25: error: a list cannot hold a Ticket; keep each Ticket in its own name\n",
    );
    fixture.write(
        "tickets.ngbl",
        format!("{TICKETS}function twice(give ticket: Ticket) returns Text\n    let used = redeem(give ticket)\n    return label(ticket)\nend function\n"),
    );
    fixture.write("main.ngbl", "use twice from \"tickets.ngbl\"\nshow 1\n");
    assert_output(
        fixture.invoke(&["check", "main.ngbl"]),
        1,
        "",
        "tickets.ngbl:16:18: error: 'ticket' was given away at 15:28 and cannot be used again; use it before that line\n",
    );
}

#[test]
fn tickets_example_changes_gives_and_releases() {
    let source = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/tickets.ngbl"
    ))
    .expect("read the tickets example");
    run(
        &source,
        r#"Ana
1
Ben
2
Cai
3
SoldOut(limit: 3)
["Ana", "Ben", "Cai"]
Eve
Ticket(owner: "Fay", seat: 7)
Fay
8
"#,
        "",
    );
}

#[test]
fn unknown_statements_list_release_and_resource_record_among_the_choices() {
    let message = compile("Student ana")
        .err()
        .expect("unknown statement")
        .to_string();
    assert!(message.contains("'release'"), "{message}");
    assert!(message.contains("'resource record'"), "{message}");
}
