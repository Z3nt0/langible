mod tooling;

use tooling::{Fixture, assert_output};

const JSON_ARGS: &[&str] = &["check", "report.ngbl", "--message-format", "json"];

#[test]
fn successful_check_returns_the_version_and_empty_array() {
    let fixture = Fixture::new();
    fixture.write("report.ngbl", "show 1\n");
    assert_output(
        fixture.invoke(JSON_ARGS),
        0,
        "{\"version\":1,\"diagnostics\":[]}\n",
        "",
    );
    assert_output(fixture.invoke(&["check", "report.ngbl"]), 0, "", "");
}

#[test]
fn reports_only_the_first_error_and_counts_scalars_tabs_and_crlf() {
    let fixture = Fixture::new();
    fixture.write(
        "report.ngbl",
        "\u{feff}show 0\r\nshow \"é𝔸\" is\tmissing\r\nshow another\r\n",
    );
    assert_output(
        fixture.invoke(JSON_ARGS),
        1,
        concat!(
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":2,"column":14,"severity":"error","message":"unknown name 'missing'","fix":null}]}"#,
            "\n"
        ),
        "",
    );
    assert_output(
        fixture.invoke(&["check", "report.ngbl"]),
        1,
        "",
        "report.ngbl:2:14: error: unknown name 'missing'\n",
    );
}

#[test]
fn fixes_retired_operators_at_the_reported_range() {
    let fixture = Fixture::new();
    for (input, expected, repaired) in [
        (
            "\u{feff}show 1 == 1\r\n",
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":8,"severity":"error","message":"'==' is not used for equality; write 'a is b'","fix":{"line":1,"column":8,"endLine":1,"endColumn":10,"replacement":"is"}}]}"#,
            "show 1 is 1\n",
        ),
        (
            "show 1==1\n",
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":7,"severity":"error","message":"'==' is not used for equality; write 'a is b'","fix":{"line":1,"column":7,"endLine":1,"endColumn":9,"replacement":" is "}}]}"#,
            "show 1 is 1\n",
        ),
        (
            "show (1)!=\t(2)\n",
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":9,"severity":"error","message":"'!=' is not used for inequality; write 'a is not b'","fix":{"line":1,"column":9,"endLine":1,"endColumn":11,"replacement":" is not"}}]}"#,
            "show (1) is not\t(2)\n",
        ),
        (
            "show 1\t!=2\n",
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":8,"severity":"error","message":"'!=' is not used for inequality; write 'a is not b'","fix":{"line":1,"column":8,"endLine":1,"endColumn":10,"replacement":"is not "}}]}"#,
            "show 1\tis not 2\n",
        ),
    ] {
        fixture.write("report.ngbl", input);
        assert_output(fixture.invoke(JSON_ARGS), 1, &format!("{expected}\n"), "");
        fixture.write("report.ngbl", repaired);
        assert_output(fixture.invoke(&["check", "report.ngbl"]), 0, "", "");
    }
}

#[test]
fn escapes_paths_and_messages_and_does_not_fix_other_errors() {
    let fixture = Fixture::new();
    #[cfg(windows)]
    let (name, json_name) = (r"nested\report.ngbl", r"nested\\report.ngbl");
    #[cfg(not(windows))]
    let (name, json_name) = ("a\"\\\t\n\u{1}é.ngbl", r#"a\"\\\t\n\u0001é.ngbl"#);
    #[cfg(windows)]
    std::fs::create_dir(fixture.path("nested")).expect("create nested source directory");
    fixture.write(name, "show \\");
    assert_output(
        fixture.invoke(&["check", name, "--message-format", "json"]),
        1,
        &(format!(
            r#"{{"version":1,"diagnostics":[{{"file":"{json_name}","line":1,"column":6,"severity":"error","message":"unsupported character '\\\\'","fix":null}}]}}"#,
        ) + "\n"),
        "",
    );
    fixture.write("report.ngbl", "show ==\n");
    assert_output(
        fixture.invoke(JSON_ARGS),
        1,
        concat!(
            r#"{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":6,"severity":"error","message":"expected a text literal or name, or a numeric/list expression","fix":null}]}"#,
            "\n"
        ),
        "",
    );
}

#[test]
fn reports_record_and_read_errors_with_the_same_schema() {
    let fixture = Fixture::new();
    let declaration = "record Student\n    name: Text\n    score: Integer\nend record\n";
    for (statement, column, message) in [
        ("show Course(title: \"Art\")", 6, "unknown record 'Course'"),
        (
            "show Student(name: \"é\")",
            6,
            "'Student' needs a value for 'score'",
        ),
        (
            "show Student(name: \"é\", age: 9)",
            25,
            "'Student' has no field 'age'; its fields are: name, score",
        ),
        (
            "read cutoff from argument 0 as Integer",
            27,
            "argument positions start at 1",
        ),
    ] {
        fixture.write("report.ngbl", format!("{declaration}{statement}\n"));
        assert_output(
            fixture.invoke(JSON_ARGS),
            1,
            &(format!(
                r#"{{"version":1,"diagnostics":[{{"file":"report.ngbl","line":5,"column":{column},"severity":"error","message":"{message}","fix":null}}]}}"#
            ) + "\n"),
            "",
        );
        assert_output(
            fixture.invoke(&["check", "report.ngbl"]),
            1,
            "",
            &format!("report.ngbl:5:{column}: error: {message}\n"),
        );
    }
}

#[test]
fn a_program_with_records_and_reads_has_no_diagnostics() {
    let fixture = Fixture::new();
    fixture.write(
        "report.ngbl",
        "record Student\n    name: Text\nend record\nread name from argument 1 as Text\nshow Student(name: name)\n",
    );
    assert_output(
        fixture.invoke(JSON_ARGS),
        0,
        "{\"version\":1,\"diagnostics\":[]}\n",
        "",
    );
}

#[test]
fn tool_failures_stay_on_standard_error() {
    let fixture = Fixture::new();
    fixture.write("invalid.ngbl", [0xff]);
    for (path, message) in [
        ("missing.ngbl", "could not read 'missing.ngbl':"),
        (
            "invalid.ngbl",
            "source file 'invalid.ngbl' must contain valid UTF-8",
        ),
        (
            "report.txt",
            "source file 'report.txt' must use the .ngbl extension",
        ),
    ] {
        let output = fixture.invoke(&["check", path, "--message-format", "json"]);
        let human = fixture.invoke(&["check", path]);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).starts_with(message));
        assert_eq!(output.stderr, human.stderr);
    }
}

#[test]
fn json_is_only_a_check_option() {
    let fixture = Fixture::new();
    for (command, format) in [("check", "xml"), ("build", "json")] {
        let output = fixture.invoke(&[command, "report.ngbl", "--message-format", format]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(output.stderr.starts_with(b"usage:"));
    }
}

#[test]
fn run_forwards_the_json_option_to_the_program() {
    let fixture = Fixture::new();
    fixture.write(
        "report.ngbl",
        "read option from argument 1 as Text\nread format from argument 2 as Text\nshow [option, format]\n",
    );
    assert_output(
        fixture.invoke(&["run", "report.ngbl", "--message-format", "json"]),
        0,
        "[\"--message-format\", \"json\"]\n",
        "",
    );
}
