use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

const STUDENTS: &str = r#"record Student
    name: Text
    score: Integer
end record
var ana = Student(name: "Ana", score: 91)
let ben = Student(name: "Ben", score: 72)
"#;

const ROADS: &str = r#"record Road
    name: Text
    length: Integer
end record
let road = Road(name: "Mill Lane", length: 12)
"#;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-records-{}-{}.ngbl",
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

fn run_students(program: &str, stdout: &str) {
    run(&format!("{STUDENTS}{program}"), stdout, "");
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

fn students_rejected(program: &str, expected: &str) {
    rejected(&format!("{STUDENTS}{program}"), expected);
}

#[test]
fn shows_records_in_the_form_that_makes_them() {
    run_students(
        r#"show ana
show Student(score: 84, name: "say \"hi\"")
show [ana, ben]
show dictionary 1 to ben end
show empty List of Student
show empty Dictionary of Text to Student
"#,
        r#"Student(name: "Ana", score: 91)
Student(name: "say \"hi\"", score: 84)
[Student(name: "Ana", score: 91), Student(name: "Ben", score: 72)]
{1 to Student(name: "Ben", score: 72)}
[]
{}
"#,
    );
}

#[test]
fn reads_fields_that_group_like_length_of() {
    run_students(
        r#"show score of ana
show name of ana
show score of ana + 5
show 2 * score of ana - score of ben
show -score of ana
show name of ana is "Ana"
let score = 1
show score of ana + score
show score of (ana)
"#,
        "91\nAna\n96\n110\n-91\ntrue\n92\n91\n",
    );
}

#[test]
fn changes_one_field_and_leaves_copies_alone() {
    run_students(
        r#"let old = ana
set score of ana to 95
show score of old
show score of ana
set score of ana to score of ana + 1
show score of ana
set name of ana to "Anya"
show ana
show old
set ana to ben
show ana
"#,
        r#"91
95
96
Student(name: "Anya", score: 96)
Student(name: "Ana", score: 91)
Student(name: "Ben", score: 72)
"#,
    );
}

#[test]
fn accepts_the_sentence_forms() {
    run(
        r#"Record Student:
    name: Text
    score: Integer
End.

Let ana start at Student(name: "Ana", score: 91).
Set score of ana to 95.
Show score of ana.
Show ana.
"#,
        "95\nStudent(name: \"Ana\", score: 95)\n",
        "",
    );
}

#[test]
fn accepts_blank_lines_bare_end_and_line_breaks_in_calls() {
    run(
        r#"record Student

    name: Text

    score: Integer
end
show Student(
    name: "Ana",
    score: 91
)
"#,
        "Student(name: \"Ana\", score: 91)\n",
        "",
    );
}

#[test]
fn reads_records_held_in_lists() {
    run_students(
        r#"let students = [ana, ben]
show length of students
show name of last item in students
show name of first item in [ben, ana]
show score of item at position 2 in students
for each student in students
    show name of student
end for
show students removing first item adding Student(name: "Cai", score: 84)
show empty List of Student adding ben
"#,
        r#"2
Ben
Ben
72
Ana
Ben
[Student(name: "Ben", score: 72), Student(name: "Cai", score: 84)]
[Student(name: "Ben", score: 72)]
"#,
    );
}

#[test]
fn reads_and_changes_records_held_in_dictionaries() {
    run_students(
        r#"var roster = dictionary "Ana" to ana end
show score of (lookup "Ana" in roster otherwise ben)
show name of (lookup "Zed" in roster otherwise ben)
var copy = lookup "Ana" in roster otherwise ben
set score of copy to 100
show score of (lookup "Ana" in roster otherwise ben)
set roster to roster changing "Ana" to copy
set roster to roster adding "Ben" as ben
for each key, student in roster
    show key
    show score of student
end for
let groups = dictionary "A" to [ana], "B" to empty List of Student end
show groups
"#,
        r#"91
Ben
91
Ana
100
Ben
72
{"A" to [Student(name: "Ana", score: 91)], "B" to []}
"#,
    );
}

#[test]
fn records_cross_function_boundaries_as_values() {
    run_students(
        r#"function raised(student: Student, amount: Integer) returns Student
    var copy = student
    set score of copy to score of copy + amount
    return copy
end function
function same(student: Student) returns Student
    return student
end function
function best(students: List of Student, start: Student) returns Student
    var leader = start
    for each student in students
        if score of student > score of leader
            set leader to student
        end if
    end for
    return leader
end function
function score_of(name: Text, roster: Dictionary of Text to Student, missing: Student) returns Integer
    return score of (lookup name in roster otherwise missing)
end function
function everyone(groups: Dictionary of Text to List of Student) returns List of Student
    return lookup "all" in groups otherwise empty List of Student
end function
show raised(ana, 4)
show ana
show same(ana)
show name of (best([ben, ana], ben))
show score_of("Ben", dictionary "Ben" to ben end, ana)
show length of (everyone(dictionary "all" to [ana, ben] end))
"#,
        r#"Student(name: "Ana", score: 95)
Student(name: "Ana", score: 91)
Student(name: "Ana", score: 91)
Ana
72
2
"#,
    );
}

#[test]
fn a_function_placed_above_the_declaration_uses_the_record() {
    run(
        r#"function made(name: Text) returns Student
    return Student(name: name, score: 0)
end function
show made("Ana")
record Student
    name: Text
    score: Integer
end record
"#,
        "Student(name: \"Ana\", score: 0)\n",
        "",
    );
}

#[test]
fn loops_keep_their_snapshot_when_the_body_changes_the_source() {
    run_students(
        r#"var group = [ana]
for each student in group
    set group to group adding student
    set score of ana to 0
    show score of student
end for
show length of group
record Marks
    marks: List of Integer
end record
var book = Marks(marks: [1, 2])
for each mark in marks of book
    if true
        set marks of book to marks of book adding mark + 10
    end if
    show mark
end for
show book
"#,
        "91\n2\n1\n2\nMarks(marks: [1, 2, 11, 12])\n",
    );
}

#[test]
fn list_fields_work_where_a_list_name_does() {
    run(
        r#"record Entry
    marks: List of Integer
    tags: List of Text
    passed: Boolean
end record
var ana = Entry(marks: [3, 5], tags: empty List of Text, passed: true)
let before = ana
set marks of ana to marks of ana adding 7
set marks of ana to marks of ana adding length of marks of ana removing first item
set tags of ana to tags of before adding "new"
set passed of ana to not passed of ana
show length of marks of ana
show first item in marks of ana
show last item in marks of ana
show item at position 2 in marks of ana
show from mark in marks of ana
    keep where mark > 4
end from
if passed of before
    show ana
end if
show before
show first item in tags of before
"#,
        r#"3
5
3
7
[5, 7]
Entry(marks: [5, 7, 3], tags: ["new"], passed: false)
Entry(marks: [3, 5], tags: [], passed: true)
"#,
        "runtime error at 23:6: cannot read the first item of an empty list\n",
    );
}

#[test]
fn length_of_reads_a_field_when_the_operand_is_a_record() {
    run(
        &format!(
            r#"{ROADS}show length of road
show length of road + 1
show length of first item in [road]
show length of (road)
var longer = road
set length of longer to length of road * 2
show length of longer
show length of [road]
"#
        ),
        "12\n13\n12\n12\n24\n1\n",
        "",
    );
    students_rejected(
        "show length of ana",
        "7:6: error: 'Student' has no field 'length'; its fields are: name, score",
    );
}

#[test]
fn evaluates_values_in_the_order_written() {
    let declaration = "record Pair\n left: Integer\n right: Integer\nend record\n";
    run(
        &format!("{declaration}show Pair(right: quotient(1, 0), left: quotient(2, 0))"),
        "",
        "runtime error at 5:18: division by zero\n",
    );
    run(
        &format!("{declaration}show Pair(left: quotient(1, 0), right: quotient(2, 0))"),
        "",
        "runtime error at 5:17: division by zero\n",
    );
}

#[test]
fn record_words_remain_usable_as_names() {
    run(
        r#"function Record(record: Integer) returns Integer
    return record + 1
end function
var record = 1
set record to Record(record)
show record
let of = 7
show of + 1
let scores = dictionary 7 to 8 end
show lookup of in scores otherwise 0
show dictionary of to 1 end
show scores has key of
"#,
        "2\n8\n8\n{7 to 1}\ntrue\n",
        "",
    );
    run_students(
        "let name = \"Zed\"\nlet of = ana\nshow name\nshow name of of\n",
        "Zed\nAna\n",
    );
    run(
        r#"record Record
    of: Integer
    first: Integer
    item: Integer
    lookup: Integer
    empty: Integer
end record
var record = Record(of: 1, first: 2, item: 3, lookup: 4, empty: 5)
set of of record to 9
show of of record
show first of record + item of record + lookup of record + empty of record
"#,
        "9\n14\n",
        "",
    );
}

#[test]
fn rejects_unknown_missing_and_repeated_fields() {
    for (program, expected) in [
        (
            "show age of ana",
            "7:6: error: 'Student' has no field 'age'; its fields are: name, score",
        ),
        (
            "set age of ana to 9",
            "7:5: error: 'Student' has no field 'age'; its fields are: name, score",
        ),
        (
            "show Student(name: \"Cai\")",
            "7:6: error: 'Student' needs a value for 'score'",
        ),
        (
            "show Student(name: \"Cai\", age: 9)",
            "7:27: error: 'Student' has no field 'age'; its fields are: name, score",
        ),
        (
            "show Student(name: \"Cai\", name: \"Dee\")",
            "7:27: error: field 'name' already has a value",
        ),
    ] {
        students_rejected(program, expected);
    }
    rejected(
        "record Point\nx: Integer\ny: Integer\nz: Integer\nend record\nshow Point(y: 1)",
        "6:6: error: 'Point' needs a value for 'x'",
    );
}

#[test]
fn rejects_values_without_labels() {
    for (program, expected) in [
        (
            "show Student(\"Cai\", 84)",
            "7:6: error: 'Student' is a record; label each value, as in 'Student(name: ...)'",
        ),
        (
            "show Student()",
            "7:6: error: 'Student' is a record; label each value, as in 'Student(name: ...)'",
        ),
        (
            "show Student(name: \"Cai\", 84)",
            "7:27: error: expected a field name and ':' before the value",
        ),
    ] {
        students_rejected(program, expected);
    }
}

#[test]
fn rejects_fields_read_from_other_values() {
    let operand = "expected a record name, a list read, or a parenthesized expression after 'of'";
    students_rejected(
        "let n = 5\nshow score of n",
        "8:15: error: expected a record, found integer",
    );
    students_rejected("show score of 5", &format!("7:15: error: {operand}"));
    students_rejected("show score of", &format!("7:14: error: {operand}"));
    students_rejected("show score of max(ana)", &format!("7:15: error: {operand}"));
}

#[test]
fn rejects_updates_the_binding_does_not_allow() {
    for (program, expected) in [
        (
            "set score of ben to 80",
            "7:14: error: cannot update immutable binding 'ben'; declare it with 'var' or 'Let ... start at' to allow updates",
        ),
        (
            "for each student in [ana]\nset score of student to 1\nend for",
            "8:14: error: cannot update immutable binding 'student'; declare it with 'var' or 'Let ... start at' to allow updates",
        ),
        (
            "function f(s: Student) returns Integer\nset score of s to 1\nreturn 1\nend function",
            "8:14: error: cannot update immutable binding 's'; declare it with 'var' or 'Let ... start at' to allow updates",
        ),
        ("set score of zed to 80", "7:14: error: unknown name 'zed'"),
        (
            "var n = 5\nset score of n to 80",
            "8:14: error: expected a record, found integer",
        ),
        (
            "set score of ana to \"95\"",
            "7:21: error: expected integer, found text",
        ),
        (
            "set score of first item in [ana] to 5",
            "7:20: error: expected 'to' after update target",
        ),
    ] {
        students_rejected(program, expected);
    }
}

#[test]
fn rejects_values_of_the_wrong_type() {
    for (program, expected) in [
        (
            "show Student(name: \"Cai\", score: \"84\")",
            "7:34: error: expected integer, found text",
        ),
        (
            "set ana to 5",
            "7:12: error: expected Student, found integer",
        ),
        (
            "show [ana, 5]",
            "7:12: error: expected Student, found integer",
        ),
        (
            "show ana is ben",
            "7:10: error: cannot compare Student with Student; 'is' compares integers, text, or Booleans",
        ),
        (
            "var group = [ana]\nset group to []",
            "8:14: error: expected List of Student, found integer list; write 'empty List of Student' for an empty list",
        ),
        (
            "show from one in [ana]\ntake 1\nend",
            "7:18: error: expected integer list, found List of Student",
        ),
        (
            "var roster = dictionary 1 to ana end\nset roster to dictionary 1 to [ana] end",
            "8:15: error: expected Dictionary of Integer to Student, found Dictionary of Integer to List of Student",
        ),
        (
            "show dictionary ana to 1 end",
            "7:17: error: dictionary keys must be Text or Integer",
        ),
        (
            "show empty Dictionary of Student to Text",
            "7:26: error: expected Text or Integer as dictionary key type",
        ),
    ] {
        students_rejected(program, expected);
    }
}

#[test]
fn records_with_matching_fields_are_different_types() {
    students_rejected(
        "record Teacher\nname: Text\nscore: Integer\nend record\nset ana to Teacher(name: \"Dee\", score: 1)",
        "11:12: error: expected Student, found Teacher",
    );
}

#[test]
fn rejects_unknown_records() {
    students_rejected(
        "show Course(title: \"Art\")",
        "7:6: error: unknown record 'Course'",
    );
    rejected(
        "function f(s: Student) returns Integer\nreturn 1\nend function",
        "1:15: error: unknown record 'Student'",
    );
    rejected(
        "let n = missing\nshow empty List of Student",
        "2:20: error: unknown record 'Student'",
    );
}

#[test]
fn unknown_records_that_look_like_built_in_types_name_the_type() {
    for (written, meant) in [
        ("Int", "Integer"),
        ("Number", "Integer"),
        ("Num", "Integer"),
        ("INTEGER", "Integer"),
        ("String", "Text"),
        ("Str", "Text"),
        ("TEXT", "Text"),
        ("Bool", "Boolean"),
        ("BOOLEAN", "Boolean"),
    ] {
        rejected(
            &format!("function f(n: {written}) returns Integer\nreturn 1\nend function"),
            &format!("1:15: error: unknown record '{written}'; did you mean '{meant}'?"),
        );
    }
}

#[test]
fn rejects_names_shared_with_a_record() {
    students_rejected(
        "let Student = 5",
        "7:5: error: name 'Student' is already declared",
    );
    students_rejected(
        "record Student\nname: Text\nend record",
        "7:8: error: name 'Student' is already declared",
    );
    rejected(
        "record Student\nname: Text\nend record\nfunction Student() returns Integer\nreturn 1\nend function",
        "4:10: error: name 'Student' is already declared",
    );
    rejected(
        "function Student() returns Integer\nreturn 1\nend function\nrecord Student\nname: Text\nend record",
        "4:8: error: name 'Student' is already declared",
    );
}

#[test]
fn rejects_malformed_declarations() {
    let field_types = "a field holds Integer, Text, Boolean, List of Integer, or List of Text";
    for (source, expected) in [
        (
            "record student\nname: Text\nend record",
            "1:8: error: record names start with a capital letter, such as 'Student'",
        ),
        (
            "record Text\nname: Text\nend record",
            "1:8: error: 'Text' is a built-in type and cannot name a record",
        ),
        (
            "record Student\nend record",
            "1:8: error: record 'Student' needs at least one field",
        ),
        (
            "record Student\nname: Text\nname: Text\nend record",
            "3:1: error: name 'name' is already declared",
        ),
        (
            "record Student\nfriends: List of Student\nend record",
            &format!("2:10: error: {field_types}"),
        ),
        (
            "record Student\nbest: Student\nend record",
            &format!("2:7: error: {field_types}"),
        ),
        (
            "record Student\nmarks: Dictionary of Text to Integer\nend record",
            &format!("2:8: error: {field_types}"),
        ),
        (
            "if true\nrecord Student\nname: Text\nend record\nend if",
            "2:1: error: records can only be declared at top level",
        ),
        (
            "record Student\nname: Text\nend function",
            "3:1: error: this 'end function' closes a 'record' opened at 1:1",
        ),
        (
            "record Student\nname: Text",
            "2:11: error: expected 'end' to close 'record' opened at 1:1",
        ),
        (
            "Record Student:\nname: Text\nend record",
            "3:1: error: unexpected 'end'; expected 'End.' for this block",
        ),
    ] {
        rejected(source, expected);
    }
}

#[test]
fn list_type_errors_offer_a_record_name() {
    rejected(
        "function f(n: List of Boolean) returns Integer\nreturn 1\nend function",
        "1:23: error: expected 'Integer' or 'Text', or a record name, after 'List of'; other list item types are not supported",
    );
}

#[test]
fn unknown_statements_list_record_among_the_choices() {
    let error = compile("Student ana").err().expect("unknown statement");
    assert!(error.to_string().contains("'record'"), "{error}");
}

#[test]
fn bounds_record_nesting_without_exhausting_the_stack() {
    let source = |opening: &str, middle: &str, closing: &str, levels: usize| {
        format!(
            "record Box\nsize: Integer\nend record\nlet box = Box(size: 1)\nshow {}{middle}{}",
            opening.repeat(levels),
            closing.repeat(levels)
        )
    };
    for (opening, middle, closing) in [
        ("Box(size: ", "1", ")"),
        ("size of (", "box", ")"),
        ("size of (Box(size: ", "1", "))"),
    ] {
        let error = compile(&source(opening, middle, closing, 140))
            .err()
            .expect("excessive nesting");
        assert!(error.to_string().contains("nesting"), "{error}");
    }
    let deepest = source("size of (Box(size: ", "1", "))", 42);
    assert!(compile(&deepest).is_ok());
    run(&deepest, "1\n", "");
}

#[test]
fn student_roster_example_reads_changes_and_returns_records() {
    let source = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/student-roster.ngbl"
    ))
    .expect("read the student-roster example");
    run(
        &source,
        r#"Ben
["Monday", "Friday"]
Cai
["Monday", "Tuesday"]
Ana
Student(name: "Ben", score: 83, absences: ["Monday", "Friday"])
Student(name: "Ben", score: 78, absences: ["Monday", "Friday"])
"#,
        "",
    );
}
