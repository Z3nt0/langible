use langible::compile;

const RECORD: &str = "record Road\n    name: Text\n    length: Integer\nend record\nlet road = Road(name: \"Mill\", length: 12)\n";
const FALLIBLE: &str = "record Low\n    score: Integer\nend record\nfunction checked(score: Integer) returns Integer or fails with Low\n    if score < 0\n        fail with Low(score: score)\n    end if\n    return score\nend function\n";
const ALWAYS: [&str; 5] = [
    "fn _ngbl_arguments",
    "fn _ngbl_error",
    "fn _ngbl_program",
    "struct _NgblArgument",
    "struct _NgblError",
];
const DISPLAY: [&str; 6] = [
    "impl _NgblField for &str",
    "impl _NgblField for [T]",
    "impl _NgblField for Vec<T>",
    "impl _NgblField for bool",
    "impl _NgblField for i64",
    "trait _NgblField",
];

fn helpers(source: &str) -> Vec<String> {
    let program = compile(source)
        .map_err(|error| error.to_string())
        .expect("the program is accepted");
    let mut helpers: Vec<_> = program
        .rust_source()
        .lines()
        .filter(|line| {
            ["fn _ngbl", "struct _Ngbl", "enum _Ngbl", "trait ", "impl"]
                .iter()
                .any(|start| line.starts_with(start))
        })
        .map(|line| {
            let line = line.trim_end_matches([' ', '{']);
            let line = line.strip_prefix("impl<T: _NgblField>").map_or_else(
                || line.to_owned(),
                |implementation| format!("impl{implementation}"),
            );
            if line.starts_with("impl") {
                line
            } else {
                line.split(['(', '<']).next().unwrap_or_default().to_owned()
            }
        })
        .collect();
    helpers.sort();
    helpers
}

fn assert_helpers(source: &str, groups: &[&[&str]]) {
    let mut expected = groups.concat();
    expected.extend(ALWAYS);
    expected.sort();
    assert_eq!(helpers(source), expected, "{source}");
}

#[test]
fn a_text_program_has_only_the_error_and_argument_count_helpers() {
    assert_helpers("show \"integer text field\"", &[]);
}

#[test]
fn reading_arguments_adds_only_the_helpers_for_their_types() {
    assert_helpers(
        "read name from argument 1 as Text\nshow name",
        &[&["impl _NgblArgument"]],
    );
    assert_helpers(
        "read count from argument 1 as Integer\nshow count",
        &[
            &DISPLAY,
            &[
                "enum _NgblIntegerError",
                "fn _ngbl_integer",
                "impl _NgblArgument",
                "impl _NgblArgument",
            ],
        ],
    );
}

#[test]
fn reading_a_file_adds_the_dictionary_helpers() {
    assert_helpers(
        "read scores from file \"scores.txt\" as Dictionary of Text to Integer",
        &[
            &DISPLAY,
            &[
                "enum _NgblIntegerError",
                "enum _NgblUpdate",
                "fn _ngbl_index",
                "fn _ngbl_integer",
                "fn _ngbl_read_file",
                "fn _ngbl_update",
                "impl<K, V> _NgblDictionary<K, V>",
                "struct _NgblDictionary",
            ],
        ],
    );
}

#[test]
fn records_add_display_helpers_only_when_displayed() {
    assert_helpers(
        &format!("{RECORD}show length of road"),
        &[&["struct _NgblRecord0"]],
    );
    for show in ["show road", "show [road]"] {
        let list: &[&str] = if show == "show road" {
            &[]
        } else {
            &["fn _ngbl_show_list"]
        };
        assert_helpers(
            &format!("{RECORD}{show}"),
            &[
                &DISPLAY,
                &["impl _NgblField for _NgblRecord0", "struct _NgblRecord0"],
                list,
            ],
        );
    }
}

#[test]
fn handled_failures_add_no_display_helpers() {
    for program in [
        "show try checked(1) otherwise 0",
        "try checked(1) as score\nshow score\notherwise as problem\nshow score of problem\nend try",
    ] {
        assert_helpers(
            &format!("{FALLIBLE}{program}"),
            &[&["fn _ngbl_enter", "struct _NgblRecord0"]],
        );
    }
}

#[test]
fn failures_that_can_stop_the_program_add_the_display_of_their_record() {
    let display: [&[&str]; 2] = [
        &DISPLAY,
        &["impl _NgblField for _NgblRecord0", "struct _NgblRecord0"],
    ];
    assert_helpers(
        &format!("{FALLIBLE}show try checked(1) otherwise fail"),
        &[display[0], display[1], &["fn _ngbl_enter"]],
    );
    assert_helpers(
        "record Low\n    score: Integer\nend record\nfail with Low(score: 1)",
        &display,
    );
}
