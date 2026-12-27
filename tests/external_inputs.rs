use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;
#[cfg(windows)]
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const SCORES: &str = "Ana, 72\nBen, 91\nCai, 84\nDee, 80\n";
const ROSTER: &str =
    "read scores from file \"roster.txt\" as Dictionary of Text to Integer\nshow scores";
const SAMPLE: &str = "Passing score\n80\nQualifying scores\n{\"Ben\" to 91, \"Cai\" to 84, \"Dee\" to 80}\nTotal qualified\n3\n";

struct Program(PathBuf);

impl Program {
    fn new(source: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "langible-inputs-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("exclusive test directory");
        fs::create_dir(path.join("src")).expect("source directory");
        fs::write(path.join("src/main.ngbl"), source).expect("write source");
        Self(path)
    }

    fn report() -> Self {
        let (_, body) = include_str!("../examples/score-report.ngbl")
            .split_once("Let qualifying_scores")
            .expect("score report body");
        Self::new(&format!(
            "Read roster_file from argument 1 as Text.\nRead passing_score from argument 2 as Integer.\nRead scores from file roster_file as Dictionary of Text to Integer.\nLet qualifying_scores{body}"
        ))
    }

    fn compiler(&self, mode: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_langible"));
        command
            .current_dir(&self.0)
            .args([mode, "src/main.ngbl"])
            .env("RUST_BACKTRACE", "1")
            .env("LANGIBLE_NO_CACHE", "1");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.compiler("run")
            .args(args)
            .output()
            .expect("run compiler")
    }

    fn build(&self) {
        let output = self
            .compiler("build")
            .args(["-o", "src/report.exe"])
            .output()
            .expect("build program");
        assert_output(output, "", "");
    }

    fn native(&self, args: &[&str]) -> Output {
        Command::new(self.0.join("src/report.exe"))
            .current_dir(&self.0)
            .args(args)
            .env("RUST_BACKTRACE", "1")
            .output()
            .expect("run executable")
    }

    fn file(&self, path: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.0.join(path), bytes).expect("write input file");
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("clean up test directory");
    }
}

fn assert_output(output: Output, stdout: &str, stderr: &str) {
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr);
    assert_eq!(output.status.code(), Some(i32::from(!stderr.is_empty())));
    assert_eq!(output.stdout, stdout.as_bytes());
}

#[test]
fn run_uses_the_supplied_roster_and_required_cutoff() {
    let program = Program::report();
    program.file("scores.txt", SCORES);
    assert_output(program.run(&["scores.txt", "80"]), SAMPLE, "");
    assert_output(
        program.run(&["scores.txt", "85"]),
        "Passing score\n85\nQualifying scores\n{\"Ben\" to 91}\nTotal qualified\n1\n",
        "",
    );
    assert_output(
        program.run(&["scores.txt", "92"]),
        "Passing score\n92\nQualifying scores\n{}\nTotal qualified\n0\n",
        "",
    );
    program.file("Niño & class.txt", SCORES);
    assert_output(program.run(&["Niño & class.txt", "80"]), SAMPLE, "");
}

#[test]
fn check_and_build_need_no_inputs_and_native_reads_from_the_working_directory() {
    let program = Program::report();
    assert_output(
        program
            .compiler("check")
            .env("PATH", "")
            .output()
            .expect("check"),
        "",
        "",
    );
    program.build();
    program.file("scores.txt", SCORES);
    assert_output(program.native(&["scores.txt", "80"]), SAMPLE, "");
}

#[test]
fn run_preserves_text_including_empty_and_option_like_arguments() {
    let program = Program::new("read x from argument 1 as Text\nshow x");
    for value in ["two words", "", "--help", "--", "  café\t\"&\"\\ "] {
        assert_output(program.run(&[value]), &format!("{value}\n"), "");
    }
}

#[test]
fn input_words_remain_available_as_bindings_and_functions() {
    let program = Program::new(
        "read read from argument 1 as Text\nlet Read = read\nlet argument = Read\nlet file = argument\nshow file",
    );
    assert_output(program.run(&["ok"]), "ok\n", "");
    let functions = Program::new(
        "function read(file: Text) returns Text\nreturn file\nend\nfunction argument(Read: Text) returns Text\nreturn read(Read)\nend\nshow argument(\"ok\")",
    );
    assert_output(functions.run(&[]), "ok\n", "");
    let functions = Program::new(
        "function Read(read: Text) returns Text\nreturn read\nend\nfunction file(argument: Text) returns Text\nreturn Read(argument)\nend\nshow file(\"ok\")",
    );
    assert_output(functions.run(&[]), "ok\n", "");
}

#[test]
fn file_paths_accept_text_expressions_and_read_dictionaries_support_indexed_updates() {
    let program = Program::new(
        r#"let dictionary = "roster.txt"
read original from file dictionary as Dictionary of Text to Integer
Read scores from file first item in [dictionary] as Dictionary of Text to Integer.
var copy = scores
set copy to copy changing "Ana" to 3
show lookup "Ana" in original otherwise 0
show lookup "Ana" in scores otherwise 0
show copy"#,
    );
    program.file("roster.txt", "Ana,2");
    assert_output(program.run(&[]), "2\n2\n{\"Ana\" to 3}\n", "");
}

#[test]
fn dictionary_named_path_function_ends_before_the_read_type() {
    let program = Program::new(
        "function dictionary() returns Text\nreturn \"roster.txt\"\nend\nread scores from file dictionary() as Dictionary of Text to Integer\nshow scores",
    );
    program.file("roster.txt", "Ana,72");
    assert_output(program.run(&[]), "{\"Ana\" to 72}\n", "");
}

#[test]
fn integer_arguments_use_signed_decimal_and_allow_spaces_and_tabs() {
    let program = Program::new("read x from argument 1 as Integer\nshow x");
    program.build();
    for (value, expected) in [
        ("-5", "-5"),
        ("007", "7"),
        (" 72 ", "72"),
        ("\t-000\t", "0"),
        ("-9223372036854775808", "-9223372036854775808"),
        ("9223372036854775807", "9223372036854775807"),
    ] {
        assert_output(program.native(&[value]), &format!("{expected}\n"), "");
    }
}

#[test]
fn missing_and_extra_arguments_are_checked_before_output() {
    let program = Program::report();
    assert_output(
        program.run(&[]),
        "",
        "runtime error at 1:1: argument 1 for 'roster_file' is missing; this program needs 2 arguments, but was given none\n",
    );
    assert_output(
        program.run(&["scores.txt"]),
        "",
        "runtime error at 2:1: argument 2 for 'passing_score' is missing; this program needs 2 arguments, but was given 1\n",
    );
    assert_output(
        program.run(&["scores.txt", "80", "85"]),
        "",
        "runtime error: this program needs 2 arguments, but was given 3\n",
    );
    let program = Program::new("show \"start\"\nread x from argument 1 as Text");
    program.build();
    assert_output(
        program.native(&[]),
        "",
        "runtime error at 2:1: argument 1 for 'x' is missing; this program needs 1 argument, but was given none\n",
    );
    assert_output(
        program.native(&["a", "b"]),
        "",
        "runtime error: this program needs 1 argument, but was given 2\n",
    );
}

#[test]
fn sparse_and_repeated_positions_report_the_first_read_of_the_lowest_missing_one() {
    let program = Program::new(
        "show \"start\"\nread z from argument 4 as Text\n  read x from argument 2 as Text\nread y from argument 2 as Integer\nshow [x,z]\nshow y",
    );
    program.build();
    assert_output(
        program.native(&["a"]),
        "",
        "runtime error at 3:3: argument 2 for 'x' is missing; this program needs 4 arguments, but was given 1\n",
    );
    assert_output(
        program.native(&["a", "007", "c", "d"]),
        "start\n[\"007\", \"d\"]\n7\n",
        "",
    );
}

#[test]
fn malformed_integer_arguments_fail_before_the_later_file_read() {
    let program = Program::report();
    program.build();
    for value in [
        "eighty",
        "72.5",
        "+72",
        "1,000",
        "",
        "-",
        "- 5",
        "72%",
        "７２",
        "99999999999999999999999999x",
    ] {
        assert_output(
            program.native(&["missing.txt", value]),
            "",
            &format!(
                "runtime error at 2:1: argument 2 for 'passing_score' must be a whole number, but it is \"{value}\"\n"
            ),
        );
    }
    assert_output(
        program.native(&["scores.txt", " \t\"a\\b\n\t "]),
        "",
        "runtime error at 2:1: argument 2 for 'passing_score' must be a whole number, but it is \"\\\"a\\\\b\\n\"\n",
    );
    for value in ["9223372036854775808", "-9223372036854775809"] {
        assert_output(
            program.native(&["scores.txt", value]),
            "",
            &format!(
                "runtime error at 2:1: argument 2 for 'passing_score' is outside the signed 64-bit range: \"{value}\"\n"
            ),
        );
    }
}

#[cfg(any(windows, unix))]
#[test]
fn non_unicode_arguments_fail_at_the_read() {
    #[cfg(windows)]
    let invalid = OsString::from_wide(&[0xd800]);
    #[cfg(unix)]
    let invalid = OsString::from_vec(vec![0xff]);
    let program = Program::new("show \"start\"\nread x from argument 1 as Text");
    let output = program
        .compiler("run")
        .arg(invalid)
        .output()
        .expect("run compiler");
    assert_output(
        output,
        "start\n",
        "runtime error at 2:1: argument 1 for 'x' is not valid Unicode text\n",
    );
}

#[test]
fn file_errors_distinguish_missing_unreadable_and_non_utf8_input() {
    let program = Program::report();
    program.build();
    assert_output(
        program.native(&["missing.txt", "80"]),
        "",
        "runtime error at 3:1: could not find the file 'missing.txt'; check the name and the folder the program runs in\n",
    );
    let folder = program.native(&[".", "80"]);
    assert_eq!(folder.status.code(), Some(1));
    assert!(folder.stdout.is_empty());
    let message = String::from_utf8(folder.stderr).expect("diagnostic");
    let reason = message
        .strip_prefix("runtime error at 3:1: could not read the file '.': ")
        .expect("folder diagnostic");
    assert!(!reason.trim().is_empty());
    assert_eq!(reason.lines().count(), 1);
    let roster = Program::new(ROSTER);
    roster.file("roster.txt", [0xff]);
    assert_output(
        roster.run(&[]),
        "",
        "runtime error at 1:1: the file 'roster.txt' is not UTF-8 text; save it as UTF-8 and try again\n",
    );
}

#[test]
fn line_breaks_in_paths_do_not_split_diagnostics() {
    let program =
        Program::new("read x from file \"no\\r\\nfile\" as Dictionary of Text to Integer");
    let output = program.run(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8(output.stderr).expect("diagnostic");
    assert!(message.contains("'no\\r\\nfile'"), "{message}");
    assert_eq!(message.lines().count(), 1);
}

#[test]
fn output_before_a_failed_file_read_is_preserved() {
    let program = Program::new(&format!("show \"start\"\n{ROSTER}"));
    assert_output(
        program.run(&[]),
        "start\n",
        "runtime error at 2:1: could not find the file 'roster.txt'; check the name and the folder the program runs in\n",
    );
}

#[test]
fn file_lines_preserve_order_and_exact_names_across_supported_encodings() {
    let program = Program::new(ROSTER);
    program.build();
    for contents in ["", " \t\n\r\n\t", "\u{feff}"] {
        program.file("roster.txt", contents);
        assert_output(program.native(&[]), "{}\n", "");
    }
    for contents in [
        "Ana, 72\nBen,91",
        "Ana, 72\r\nBen,91\r\n",
        "\u{feff}Ana, 72\nBen,91\r\n",
        "\t Ana \t, 0072\t\n \t\r\nBen,91\n",
    ] {
        program.file("roster.txt", contents);
        assert_output(program.native(&[]), "{\"Ana\" to 72, \"Ben\" to 91}\n", "");
    }
    program.file("roster.txt", "Niño, 88\nniño,-5\nA\rB,0");
    assert_output(
        program.native(&[]),
        "{\"Niño\" to 88, \"niño\" to -5, \"A\\rB\" to 0}\n",
        "",
    );
}

#[test]
fn bad_rows_report_the_first_problem_including_physical_line_numbers() {
    let program = Program::new(ROSTER);
    program.build();
    for (contents, line, message) in [
        (
            "Ana, 72\nBen, eighty",
            2,
            "must have a whole number after the comma, but it has \"eighty\"",
        ),
        (
            "Ana, 72\nBen,",
            2,
            "must have a whole number after the comma, but it has \"\"",
        ),
        (
            "Ana, 72\n\nBen 91",
            3,
            "must have text, one comma, then a whole number",
        ),
        (", 72", 1, "must have text, one comma, then a whole number"),
        (
            "Santos, Ana, 72",
            1,
            "must have text, one comma, then a whole number",
        ),
        (
            "\"Santos, Ana\",72",
            1,
            "has a double quote, which is not supported",
        ),
        (
            "Ana, 9223372036854775808",
            1,
            "has a number outside the signed 64-bit range: \"9223372036854775808\"",
        ),
        (
            "Ana, 72\nBen, 91\nAna, 80",
            3,
            "repeats \"Ana\" from line 1",
        ),
        (
            "\nAna, 72\n \t\n Ana , 90",
            4,
            "repeats \"Ana\" from line 2",
        ),
        (
            "Ana,1\nAna,+2\n\"",
            2,
            "must have a whole number after the comma, but it has \"+2\"",
        ),
        (
            "Name, Score",
            1,
            "must have a whole number after the comma, but it has \"Score\"",
        ),
        (
            "Ana,72\r",
            1,
            "must have a whole number after the comma, but it has \"72\\r\"",
        ),
    ] {
        program.file("roster.txt", contents);
        assert_output(
            program.native(&[]),
            "",
            &format!("runtime error at 1:1: line {line} of 'roster.txt' {message}\n"),
        );
    }
}

#[test]
fn check_reports_invalid_sources_positions_types_and_sentence_punctuation() {
    for (source, position, message) in [
        (
            "read x from argument 0 as Integer",
            "1:22",
            "argument positions start at 1",
        ),
        (
            "read x from argument n as Integer",
            "1:22",
            "expected a position such as 1 after 'argument'",
        ),
        (
            "read x from \"a.txt\" as Text",
            "1:13",
            "expected 'argument' or 'file' after 'from'",
        ),
        (
            "read x from file 5 as Dictionary of Text to Integer",
            "1:18",
            "expected text, found integer",
        ),
        (
            "read x from argument 1",
            "1:23",
            "expected 'as' and a type after the input",
        ),
        (
            "read x from argument 1 as Boolean",
            "1:27",
            "an argument can be read as Text or Integer",
        ),
        (
            "read x from file \"a.txt\" as Text",
            "1:29",
            "a file can be read as Dictionary of Text to Integer",
        ),
        (
            "Read x from argument 1 as Text",
            "1:31",
            "expected '.' after the sentence",
        ),
    ] {
        rejected_at(source, position, message);
    }
}

fn rejected_at(source: &str, position: &str, message: &str) {
    let program = Program::new(source);
    let output = program.compiler("check").output().expect("check");
    assert_output(
        output,
        "",
        &format!("src/main.ngbl:{position}: error: {message}\n"),
    );
}

#[test]
fn read_is_a_fixed_top_level_declaration() {
    for source in [
        "if true\n  read x from argument 1 as Text\nend",
        "function f() returns Text\n  read x from argument 1 as Text\n  return x\nend",
        "Repeat 1 times:\n  Read x from argument 1 as Text.\nEnd.",
    ] {
        rejected_at(
            source,
            "2:3",
            "read is only allowed at top level, outside blocks and functions",
        );
    }
    rejected_at(
        "read x from argument 1 as Text\nset x to \"b\"",
        "2:5",
        "cannot update immutable binding 'x'; declare it with 'var' or 'Let ... start at' to allow updates",
    );
    rejected_at(
        "let x = 1\nread x from argument 1 as Text",
        "2:6",
        "name 'x' is already declared",
    );
}
