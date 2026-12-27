mod tooling;

use std::fs;
use std::path::MAIN_SEPARATOR_STR;
use std::process::Command;

use tooling::{Fixture, assert_output};

const PEOPLE: &str = r#"record Student
    name: Text
    score: Integer
end record

record MissingStudent
    name: Text
end record

function find_student(wanted: Text, students: List of Student) returns Student or fails with MissingStudent
    for each student in students
        if name of student is wanted
            return student
        end if
    end for
    fail with MissingStudent(name: wanted)
end function
"#;

const REPORT: &str = r#"use Student, find_student from "people.ngbl"

let students = [
    Student(name: "Ana", score: 72),
    Student(name: "Ben", score: 91)
]

for each wanted in ["Ben", "Zed"]
    try find_student(wanted, students) as student
        show student
    otherwise as problem
        show "No student has this name"
        show name of problem
    end try
end for
"#;

const REPORT_OUTPUT: &str = "Student(name: \"Ben\", score: 91)\nNo student has this name\nZed\n";

fn write_files(fixture: &Fixture, files: &[(&str, &str)]) {
    for (name, source) in files {
        let path = fixture.path(name);
        let folder = path.parent().expect("a test file is in a folder");
        fs::create_dir_all(folder).expect("create source folder");
        fs::write(path, source).expect("write source");
    }
}

fn project(files: &[(&str, &str)]) -> Fixture {
    let fixture = Fixture::new();
    write_files(&fixture, files);
    fixture
}

fn runs(files: &[(&str, &str)], stdout: &str) {
    let fixture = project(files);
    assert_output(fixture.invoke(&["run", "report.ngbl"]), 0, stdout, "");
}

fn stops(files: &[(&str, &str)], stdout: &str, stderr: &str) {
    let fixture = project(files);
    let output = fixture.invoke(&["run", "report.ngbl"]);
    assert_output(output, 1, stdout, &format!("{stderr}\n"));
}

fn rejects(files: &[(&str, &str)], expected: &str) {
    let fixture = project(files);
    let output = fixture.invoke(&["check", "report.ngbl"]);
    assert_output(output, 1, "", &format!("{expected}\n"));
}

fn edited(source: &str, line: usize, old: &str, new: &str) -> String {
    let mut lines: Vec<_> = source.lines().map(str::to_owned).collect();
    assert!(lines[line - 1].contains(old), "line {line} holds {old}");
    lines[line - 1] = lines[line - 1].replace(old, new);
    lines.join("\n") + "\n"
}

fn inserted(source: &str, line: usize, text: &str) -> String {
    let mut lines: Vec<_> = source.lines().collect();
    lines.insert(line - 1, text);
    lines.join("\n") + "\n"
}

#[test]
fn the_worked_example_runs_in_both_forms() {
    runs(
        &[("people.ngbl", PEOPLE), ("report.ngbl", REPORT)],
        REPORT_OUTPUT,
    );
    let sentence = edited(
        REPORT,
        1,
        r#"use Student, find_student from "people.ngbl""#,
        r#"Use Student, find_student from "people.ngbl"."#,
    );
    runs(
        &[("people.ngbl", PEOPLE), ("report.ngbl", &sentence)],
        REPORT_OUTPUT,
    );
}

#[test]
fn edits_to_the_worked_example_report_the_documented_diagnostics() {
    let fixture = project(&[("people.ngbl", PEOPLE), ("report.ngbl", REPORT)]);
    assert_output(fixture.invoke(&["check", "report.ngbl"]), 0, "", "");
    for (line, old, new, expected) in [
        (
            1,
            "people",
            "peple",
            "report.ngbl:1:32: error: cannot find file 'peple.ngbl'",
        ),
        (
            1,
            "find_student",
            "find_studnt",
            "report.ngbl:1:14: error: 'people.ngbl' has no record or function named 'find_studnt'",
        ),
        (
            1,
            ", find_student",
            "",
            "report.ngbl:9:9: error: unknown function 'find_student'",
        ),
        (
            1,
            "Student, ",
            "",
            "report.ngbl:4:5: error: unknown record 'Student'",
        ),
        (
            5,
            "91",
            "\"91\"",
            "report.ngbl:5:33: error: expected integer, found text",
        ),
        (
            9,
            "students)",
            "[\"Ana\"])",
            "report.ngbl:9:30: error: expected List of Student, found text list",
        ),
    ] {
        rejects(
            &[
                ("people.ngbl", PEOPLE),
                ("report.ngbl", &edited(REPORT, line, old, new)),
            ],
            expected,
        );
    }
    for (people, expected) in [
        (
            edited(PEOPLE, 13, "student", "wanted"),
            "people.ngbl:13:20: error: expected Student, found text",
        ),
        (
            format!("{PEOPLE}show 1\n"),
            "people.ngbl:18:1: error: a file that another file uses can only contain 'use', records, and functions",
        ),
        (
            inserted(PEOPLE, 1, "use pass_mark from \"report.ngbl\""),
            "people.ngbl:1:20: error: files cannot use each other: report.ngbl uses people.ngbl, which uses report.ngbl",
        ),
    ] {
        rejects(
            &[("people.ngbl", &people), ("report.ngbl", REPORT)],
            expected,
        );
    }
    for (report, expected) in [
        (
            inserted(
                REPORT,
                2,
                "function find_student() returns Integer\n    return 1\nend function",
            ),
            "report.ngbl:2:10: error: name 'find_student' is already declared",
        ),
        (
            inserted(REPORT, 1, "let limit = 80"),
            "report.ngbl:2:1: error: 'use' lines must come before every other statement",
        ),
    ] {
        rejects(
            &[("people.ngbl", PEOPLE), ("report.ngbl", &report)],
            expected,
        );
    }
}

#[test]
fn an_unhandled_failure_from_a_used_file_stops_at_the_start_file() {
    let mut lines: Vec<_> = REPORT.lines().take(7).collect();
    lines.push("show try find_student(\"Zed\", students) otherwise fail");
    let report = lines.join("\n");
    let files = [("people.ngbl", PEOPLE), ("report.ngbl", report.as_str())];
    let fixture = project(&files);
    assert_output(fixture.invoke(&["check", "report.ngbl"]), 0, "", "");
    stops(
        &files,
        "",
        "runtime error at 8:6: unhandled failure: MissingStudent(name: \"Zed\")",
    );
}

#[test]
fn paths_start_from_the_file_that_uses_them_not_the_current_folder() {
    let fixture = project(&[
        ("reports/people.ngbl", PEOPLE),
        ("reports/report.ngbl", REPORT),
    ]);
    let start = "reports/report.ngbl";
    assert_output(fixture.invoke(&["run", start]), 0, REPORT_OUTPUT, "");
    write_files(&fixture, &[(start, &edited(REPORT, 1, "people", "peple"))]);
    assert_output(
        fixture.invoke(&["check", start]),
        1,
        "",
        "reports/report.ngbl:1:32: error: cannot find file 'peple.ngbl'\n",
    );
    write_files(
        &fixture,
        &[
            (start, REPORT),
            (
                "reports/people.ngbl",
                &edited(PEOPLE, 13, "student", "wanted"),
            ),
        ],
    );
    assert_output(
        fixture.invoke(&["check", start]),
        1,
        "",
        &format!(
            "reports{MAIN_SEPARATOR_STR}people.ngbl:13:20: error: expected Student, found text\n"
        ),
    );
}

#[test]
fn folders_and_parent_folders_reach_files_with_spaces_and_unicode() {
    let fixture = project(&[
        (
            "main/report.ngbl",
            "use total from \"parts/two words é猫.ngbl\"\nuse half from \".././shared//math.ngbl\"\nshow half(total(3))\n",
        ),
        (
            "main/parts/two words é猫.ngbl",
            "use half from \"../../shared/math.ngbl\"\nfunction total(n: Integer) returns Integer\n    return half(n * 4) + 2\nend function\n",
        ),
        (
            "shared/math.ngbl",
            "function half(n: Integer) returns Integer\n    return quotient(n, 2)\nend function\n",
        ),
    ]);
    let output = fixture.invoke(&["run", "main/report.ngbl"]);
    assert_output(output, 0, "4\n", "");
    write_files(&fixture, &[("shared/math.ngbl", "function")]);
    let separator = MAIN_SEPARATOR_STR;
    assert_output(
        fixture.invoke(&["check", "main/report.ngbl"]),
        1,
        "",
        &format!(
            "main{separator}..{separator}shared{separator}math.ngbl:1:9: error: expected a binding name\n"
        ),
    );
}

#[test]
fn use_lines_with_unusable_paths_or_names_are_rejected() {
    const FOLDERS: &str = "separate folders with '/' in the path to a used file";
    const ABSOLUTE: &str =
        "write the path to a used file from this file's folder, not from the top of the disk";
    const EXTENSION: &str = "a used file must have the .ngbl extension";
    const NAMES: &str = "expected the names to use before 'from'";
    for (line, column, message) in [
        (r#"use a from "people.txt""#, 12, EXTENSION),
        (r#"use a from "people.NGBL""#, 12, EXTENSION),
        (r#"use a from "people""#, 12, EXTENSION),
        (r#"use a from "folder/.ngbl""#, 12, EXTENSION),
        (r#"use a from "people.ngbl/""#, 12, EXTENSION),
        (r#"use a from """#, 12, EXTENSION),
        (r#"use a from "/people.ngbl""#, 12, ABSOLUTE),
        (r#"use a from "C:/people.ngbl""#, 12, ABSOLUTE),
        (r#"use a from "shared/C:/people.ngbl""#, 12, ABSOLUTE),
        (r#"use a from "shared\\people.ngbl""#, 12, FOLDERS),
        (r#"use a from "shared\names.ngbl""#, 12, FOLDERS),
        (
            "use a from people",
            12,
            "expected a file name in quotes after 'from'",
        ),
        (
            "use a from",
            11,
            "expected a file name in quotes after 'from'",
        ),
        (r#"use from "people.ngbl""#, 5, NAMES),
        (r#"use a, from "people.ngbl""#, 8, NAMES),
        ("use", 4, NAMES),
        (
            r#"use a "people.ngbl""#,
            7,
            "expected ',' or 'from' after a name to use",
        ),
        (
            r#"use let from "people.ngbl""#,
            5,
            "'let' is a reserved word and cannot name a binding",
        ),
        (
            r#"Use a from "people.ngbl""#,
            25,
            "expected '.' after the sentence",
        ),
        (
            r#"use a from "people.ngbl"."#,
            25,
            "expected a newline after the statement",
        ),
    ] {
        rejects(
            &[("report.ngbl", line)],
            &format!("report.ngbl:1:{column}: error: {message}"),
        );
    }
}

#[test]
fn use_lines_come_before_every_other_statement() {
    let late = "'use' lines must come before every other statement";
    for (source, position) in [
        ("show 1\nuse a from \"people.ngbl\"\n", "2:1"),
        ("if true\n    use a from \"people.ngbl\"\nend if\n", "2:5"),
        (
            "function f() returns Integer\n    Use a from \"people.ngbl\".\n    return 1\nend function\n",
            "2:5",
        ),
    ] {
        rejects(
            &[("report.ngbl", source)],
            &format!("report.ngbl:{position}: error: {late}"),
        );
    }
}

#[test]
fn unreadable_used_files_are_reported_at_their_path() {
    let fixture = project(&[
        ("report.ngbl", "use a from \"people.ngbl\"\n"),
        ("folder.ngbl/inside.txt", ""),
    ]);
    fixture.write("people.ngbl", [b's', b'h', 0xff]);
    assert_output(
        fixture.invoke(&["check", "report.ngbl"]),
        1,
        "",
        "report.ngbl:1:12: error: source file 'people.ngbl' must contain valid UTF-8\n",
    );
    fixture.write("report.ngbl", "use a from \"folder.ngbl\"\n");
    let error = fs::read_to_string(fixture.path("folder.ngbl")).expect_err("a folder is not text");
    assert_output(
        fixture.invoke(&["check", "report.ngbl"]),
        1,
        "",
        &format!("report.ngbl:1:12: error: could not read 'folder.ngbl': {error}\n"),
    );
}

#[test]
fn cycles_name_every_file_on_the_way_round() {
    rejects(
        &[("report.ngbl", "use a from \"report.ngbl\"\n")],
        "report.ngbl:1:12: error: files cannot use each other: report.ngbl uses report.ngbl",
    );
    rejects(
        &[
            ("report.ngbl", "use a from \"parts/a.ngbl\"\n"),
            ("parts/a.ngbl", "use b from \"../b.ngbl\"\n"),
            ("b.ngbl", "use c from \"c.ngbl\"\n"),
            ("c.ngbl", "\nuse a, x from \"./parts/../parts/a.ngbl\"\n"),
        ],
        "c.ngbl:2:15: error: files cannot use each other: parts/a.ngbl uses b.ngbl, which uses c.ngbl, which uses parts/a.ngbl",
    );
}

#[test]
fn a_built_program_does_not_need_its_sources() {
    let fixture = project(&[("people.ngbl", PEOPLE), ("report.ngbl", REPORT)]);
    assert_output(fixture.invoke(&["build", "report.ngbl"]), 0, "", "");
    fs::remove_file(fixture.path("people.ngbl")).expect("remove the used file");
    fs::remove_file(fixture.path("report.ngbl")).expect("remove the start file");
    let executable = fixture
        .path("report")
        .with_extension(std::env::consts::EXE_EXTENSION);
    let output = Command::new(executable).output().expect("run the program");
    assert_output(output, 0, REPORT_OUTPUT, "");
}

#[test]
fn a_record_from_a_third_file_has_one_type_everywhere() {
    runs(
        &[
            (
                "shapes.ngbl",
                "record Box\n    size: Integer\nend record\nrecord Lid\n    size: Integer\nend record\n",
            ),
            (
                "boxes.ngbl",
                "use Box from \"shapes.ngbl\"\nrecord Pile\n    count: Integer\nend record\nfunction bigger(box: Box) returns Box\n    return Box(size: size of box + count of Pile(count: 1))\nend function\n",
            ),
            (
                "report.ngbl",
                "use bigger from \"boxes.ngbl\"\nuse Lid, Box from \"shapes.ngbl\"\nrecord Mine\n    box_count: Integer\nend record\nlet boxes = [bigger(Box(size: 1)), Box(size: 5)]\nshow boxes\nshow [Lid(size: 7)]\nshow Mine(box_count: length of boxes)\n",
            ),
        ],
        "[Box(size: 2), Box(size: 5)]\n[Lid(size: 7)]\nMine(box_count: 2)\n",
    );
}

#[test]
fn two_paths_to_one_file_give_one_type() {
    let source = |second: &str| {
        format!(
            "use Student from \"people.ngbl\"\nuse find_student from \"{second}\"\nshow try find_student(\"Ana\", [Student(name: \"Ana\", score: 1)]) otherwise fail\n"
        )
    };
    let expected = "Student(name: \"Ana\", score: 1)\n";
    let fixture = project(&[
        ("reports/people.ngbl", PEOPLE),
        ("reports/report.ngbl", &source("../reports/people.ngbl")),
    ]);
    let run = ["run", "reports/report.ngbl"];
    assert_output(fixture.invoke(&run), 0, expected, "");
    if cfg!(windows) {
        write_files(&fixture, &[("reports/report.ngbl", &source("PEOPLE.ngbl"))]);
        assert_output(fixture.invoke(&run), 0, expected, "");
        write_files(
            &fixture,
            &[("reports/report.ngbl", "use a from \"Report.ngbl\"\n")],
        );
        assert_output(
            fixture.invoke(&["check", "reports/report.ngbl"]),
            1,
            "",
            "reports/report.ngbl:1:12: error: files cannot use each other: report.ngbl uses report.ngbl\n",
        );
    }
}

#[test]
fn records_with_one_name_from_two_files_are_different_types() {
    let student = "record Student\n    name: Text\nend record\n";
    let people = format!(
        "{student}function first_name(student: Student) returns Text\n    return name of student\nend function\nfunction names(students: List of Student) returns Integer\n    return length of students\nend function\nfunction absent() returns Integer or fails with Student\n    fail with Student(name: \"Ana\")\nend function\n"
    );
    let school = format!(
        "{student}function new_student() returns Student\n    return Student(name: \"Ben\")\nend function\n"
    );
    let uses = "use first_name, names, absent from \"people.ngbl\"\nuse new_student from \"parts/school.ngbl\"\n";
    let reject = |body: &str, expected: &str| {
        rejects(
            &[
                ("people.ngbl", people.as_str()),
                ("parts/school.ngbl", school.as_str()),
                ("report.ngbl", &format!("{uses}{body}")),
            ],
            expected,
        );
    };
    reject(
        "show first_name(new_student())\n",
        "report.ngbl:3:17: error: expected Student from \"people.ngbl\", found Student from \"parts/school.ngbl\"",
    );
    reject(
        "show names([new_student()])\n",
        "report.ngbl:3:12: error: expected List of Student from \"people.ngbl\", found List of Student from \"parts/school.ngbl\"",
    );
    reject(
        "record Student\n    name: Text\nend record\nshow first_name(Student(name: \"Cai\"))\n",
        "report.ngbl:6:17: error: expected Student from \"people.ngbl\", found Student from \"report.ngbl\"",
    );
    reject(
        "try absent() as value\n    show value\notherwise as problem\n    show problem is new_student()\nend try\n",
        "report.ngbl:6:18: error: cannot compare Student from \"people.ngbl\" with Student from \"parts/school.ngbl\"; 'is' compares integers, text, or Booleans",
    );
    reject(
        "record Student\n    name: Text\nend record\nfunction f() returns Integer or fails with Student\n    return try absent() otherwise fail\nend function\n",
        "report.ngbl:7:35: error: 'absent' fails with Student from \"people.ngbl\", but 'f' fails with Student from \"report.ngbl\"; use a 'try' block to change the failure",
    );
    reject(
        "show first_name(1)\n",
        "report.ngbl:3:17: error: expected Student, found integer",
    );
}

#[test]
fn each_file_calls_its_own_helper() {
    runs(
        &[
            (
                "people.ngbl",
                "function helper() returns Integer\n    return 1\nend function\nfunction total() returns Integer\n    return helper() + 10\nend function\n",
            ),
            (
                "report.ngbl",
                "use total from \"people.ngbl\"\nfunction helper() returns Integer\n    return 2\nend function\nshow total()\nshow helper()\n",
            ),
        ],
        "11\n2\n",
    );
}

#[test]
fn listed_names_act_like_declarations_in_the_current_file() {
    let total = "record Mark\n    score: Integer\nend record\nfunction total() returns Integer\n    return 1\nend function\n";
    for (report, expected) in [
        (
            "use total, total from \"people.ngbl\"\n",
            "report.ngbl:1:12: error: name 'total' is already declared",
        ),
        (
            "use total from \"people.ngbl\"\nuse total from \"other.ngbl\"\n",
            "report.ngbl:2:5: error: name 'total' is already declared",
        ),
        (
            "use total from \"people.ngbl\"\nlet total = 1\n",
            "report.ngbl:2:5: error: name 'total' is already declared",
        ),
        (
            "use Mark from \"people.ngbl\"\nrecord Mark\n    score: Integer\nend record\n",
            "report.ngbl:2:8: error: name 'Mark' is already declared",
        ),
        (
            "use Mark from \"people.ngbl\"\nshow Mark(1)\n",
            "report.ngbl:2:6: error: 'Mark' is a record; label each value, as in 'Mark(score: ...)'",
        ),
        (
            "use passed_on from \"other.ngbl\"\nuse Mark from \"chain.ngbl\"\n",
            "report.ngbl:2:5: error: 'chain.ngbl' has no record or function named 'Mark'",
        ),
    ] {
        rejects(
            &[
                ("people.ngbl", total),
                (
                    "other.ngbl",
                    "function total() returns Integer\n    return 2\nend function\nfunction passed_on() returns Integer\n    return 3\nend function\n",
                ),
                ("chain.ngbl", "use Mark from \"people.ngbl\"\n"),
                ("report.ngbl", report),
            ],
            expected,
        );
    }
}

#[test]
fn words_of_the_use_line_stay_available_as_names() {
    runs(
        &[
            (
                "people.ngbl",
                "function from(use: Integer) returns Integer\n    return use\nend function\nfunction use() returns Integer\n    return 4\nend function\nrecord Use\n    from: Integer\nend record\n",
            ),
            (
                "report.ngbl",
                "use from, use, Use from \"people.ngbl\"\nuse pass_mark from \"marks.ngbl\"\nshow from(use()) + pass_mark()\nshow Use(from: 1)\n",
            ),
            (
                "marks.ngbl",
                "use from from \"people.ngbl\"\nfunction pass_mark() returns Integer\n    return from(76)\nend function\n",
            ),
        ],
        "80\nUse(from: 1)\n",
    );
}

#[test]
fn a_runtime_error_names_the_file_only_when_it_is_a_used_file() {
    let people = "function find(wanted: Integer) returns Integer\n    return wanted\nend function\n\nfunction share(total: Integer, count: Integer) returns Integer\n    if count is 0\n        return total\n    end if\n    return quotient(total, count - 1)\nend function\n";
    let share = "use share from \"../shared/people.ngbl\"\nfunction outer(count: Integer) returns Integer\n    return 1 + share(10, count)\nend function\nfunction overflow() returns Integer\n    return 9223372036854775807 + 1\nend function\n";
    let run = |body: &str, stdout: &str, stderr: &str| {
        let fixture = project(&[
            ("shared/people.ngbl", people),
            ("main/middle.ngbl", share),
            (
                "main/report.ngbl",
                &format!(
                    "use share from \"../shared/people.ngbl\"\nuse outer, overflow from \"middle.ngbl\"\n{body}"
                ),
            ),
        ]);
        let output = fixture.invoke(&["run", "main/report.ngbl"]);
        assert_output(output, 1, stdout, &format!("{stderr}\n"));
    };
    let division = "runtime error in ../shared/people.ngbl at 9:12: division by zero";
    run("show share(10, 3)\nshow share(10, 1)\n", "5\n", division);
    run("show outer(1)\n", "", division);
    run(
        "show overflow()\n",
        "",
        "runtime error in middle.ngbl at 6:32: integer overflow",
    );
    run(
        "show share(quotient(1, 0), 1)\n",
        "",
        "runtime error at 3:12: division by zero",
    );
}

#[test]
fn a_file_name_is_written_as_text_in_a_runtime_error() {
    stops(
        &[
            (
                "{odd} name's 100%.ngbl",
                "function broken() returns Integer\n    return quotient(1, 0)\nend function\n",
            ),
            (
                "report.ngbl",
                "use broken from \"{odd} name's 100%.ngbl\"\nshow broken()\n",
            ),
        ],
        "",
        "runtime error in {odd} name's 100%.ngbl at 2:12: division by zero",
    );
}

#[test]
fn recursion_in_a_used_file_reaches_the_same_call_limit() {
    let down = "function down(n: Integer) returns Integer\n    if n is 0\n        return 0\n    end if\n    return down(n - 1)\nend function\n";
    let report = "use down from \"people.ngbl\"\nshow down(127)\nshow down(128)\n";
    stops(
        &[("people.ngbl", down), ("report.ngbl", report)],
        "0\n",
        "runtime error in people.ngbl at 5:12: function call depth exceeds 128",
    );
}

#[test]
fn a_used_file_holds_only_declarations_and_checks_on_its_own() {
    let message = "a file that another file uses can only contain 'use', records, and functions";
    for statement in [
        "let limit = 80",
        "read limit from argument 1 as Integer",
        "if true\n    show 1\nend if",
        "for each n in [1]\n    show n\nend for",
    ] {
        let people = format!("{PEOPLE}\n{statement}\n");
        let fixture = project(&[("people.ngbl", people.as_str()), ("report.ngbl", REPORT)]);
        assert_output(fixture.invoke(&["check", "people.ngbl"]), 0, "", "");
        assert_output(
            fixture.invoke(&["check", "report.ngbl"]),
            1,
            "",
            &format!("people.ngbl:19:1: error: {message}\n"),
        );
    }
}

#[test]
fn a_failure_passes_through_files_that_do_not_list_its_record() {
    runs(
        &[
            ("people.ngbl", PEOPLE),
            (
                "middle.ngbl",
                "use Student, MissingStudent, find_student from \"people.ngbl\"\nfunction score_of(name: Text) returns Integer or fails with MissingStudent\n    let found = try find_student(name, [Student(name: \"Ana\", score: 72)]) otherwise fail\n    return score of found\nend function\n",
            ),
            (
                "report.ngbl",
                "use score_of from \"middle.ngbl\"\nshow try score_of(\"Ana\") otherwise 0\ntry score_of(\"Zed\") as score\n    show score\notherwise as problem\n    show problem\nend try\n",
            ),
        ],
        "72\nMissingStudent(name: \"Zed\")\n",
    );
}

#[test]
fn files_are_read_in_use_order_and_checked_used_files_first() {
    let broken_type = "function f() returns Integer\n    return \"a\"\nend function\n";
    let type_error = "error: expected integer, found text";
    for (files, expected) in [
        (
            [
                ("report.ngbl", "use f from \"missing.ngbl\"\n#\n"),
                ("a.ngbl", ""),
                ("b.ngbl", ""),
            ],
            "report.ngbl:1:12: error: cannot find file 'missing.ngbl'".to_owned(),
        ),
        (
            [
                ("report.ngbl", "use f from \"a.ngbl\"\nshow \"x\" #\n"),
                ("a.ngbl", broken_type),
                ("b.ngbl", ""),
            ],
            "report.ngbl:2:10: error: unsupported character '#'".to_owned(),
        ),
        (
            [
                (
                    "report.ngbl",
                    "use f from \"a.ngbl\"\nuse g from \"b.ngbl\"\nshow 1 +\n",
                ),
                ("a.ngbl", "function"),
                ("b.ngbl", "function"),
            ],
            "a.ngbl:1:9: error: expected a binding name".to_owned(),
        ),
        (
            [
                (
                    "report.ngbl",
                    "use f from \"a.ngbl\"\nuse missing from \"b.ngbl\"\nshow absent\n",
                ),
                ("a.ngbl", broken_type),
                ("b.ngbl", broken_type),
            ],
            format!("a.ngbl:2:12: {type_error}"),
        ),
    ] {
        rejects(&files, &expected);
    }
}

#[test]
fn a_file_with_a_byte_order_mark_and_crlf_can_be_used() {
    runs(
        &[
            (
                "people.ngbl",
                "\u{feff}function mark() returns Integer\r\n    return 80\r\nend function\r\n",
            ),
            (
                "report.ngbl",
                "\u{feff}\r\nuse mark from \"people.ngbl\"\r\n\r\nshow mark()",
            ),
        ],
        "80\n",
    );
}

#[test]
fn json_diagnostics_name_the_used_file_and_fix_its_text() {
    let fixture = project(&[
        (
            "main/report.ngbl",
            "use same from \"../parts/people.ngbl\"\nshow same(1)\n",
        ),
        (
            "parts/people.ngbl",
            "function same(n: Integer) returns Boolean\n    return n==1\nend function\n",
        ),
    ]);
    let check = ["check", "main/report.ngbl", "--message-format", "json"];
    let file = if cfg!(windows) {
        r"main\\..\\parts\\people.ngbl"
    } else {
        "main/../parts/people.ngbl"
    };
    assert_output(
        fixture.invoke(&check),
        1,
        &format!(
            r#"{{"version":1,"diagnostics":[{{"file":"{file}","line":2,"column":13,"severity":"error","message":"'==' is not used for equality; write 'a is b'","fix":{{"line":2,"column":13,"endLine":2,"endColumn":15,"replacement":" is "}}}}]}}{}"#,
            "\n"
        ),
        "",
    );
    write_files(&fixture, &[("parts/people.ngbl", "")]);
    assert_output(
        fixture.invoke(&check),
        1,
        concat!(
            r#"{"version":1,"diagnostics":[{"file":"main/report.ngbl","line":1,"column":5,"severity":"error","message":"'../parts/people.ngbl' has no record or function named 'same'","fix":null}]}"#,
            "\n"
        ),
        "",
    );
}

#[test]
fn changing_a_used_file_changes_the_cached_program() {
    let marks =
        |mark: u8| format!("function mark() returns Integer\n    return {mark}\nend function\n");
    let fixture = project(&[
        ("marks.ngbl", &marks(80)),
        ("report.ngbl", "use mark from \"marks.ngbl\"\nshow mark()\n"),
    ]);
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_langible"))
            .env_remove("LANGIBLE_NO_CACHE")
            .env("LANGIBLE_CACHE_DIR", fixture.path("cache"))
            .current_dir(fixture.path(""))
            .args(["run", "report.ngbl"])
            .output()
            .expect("start langible")
    };
    assert_output(run(), 0, "80\n", "");
    assert_output(run(), 0, "80\n", "");
    write_files(&fixture, &[("marks.ngbl", &marks(85))]);
    assert_output(run(), 0, "85\n", "");
    let entries = fs::read_dir(fixture.path("cache"))
        .expect("the cache holds the programs")
        .count();
    assert_eq!(entries, 2);
}
