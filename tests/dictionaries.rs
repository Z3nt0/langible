use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn run(source: &str, stdout: &str, stderr: &str) {
    let path = std::env::temp_dir().join(format!(
        "langible-dictionaries-{}-{}.ngbl",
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
    assert_eq!(output.stdout, stdout.as_bytes());
}

#[test]
fn score_report_uses_an_inclusive_cutoff_and_roster_order() {
    let source = include_str!("../examples/score-report.ngbl");
    run(
        source,
        "Passing score\n80\nQualifying scores\n{\"Ben\" to 91, \"Cai\" to 84, \"Dee\" to 80}\nTotal qualified\n3\n",
        "",
    );
    run(
        &source.replace("Let passing_score be 80.", "Let passing_score be 85."),
        "Passing score\n85\nQualifying scores\n{\"Ben\" to 91}\nTotal qualified\n1\n",
        "",
    );
    run(
        &source.replace("Let passing_score be 80.", "Let passing_score be 92."),
        "Passing score\n92\nQualifying scores\n{}\nTotal qualified\n0\n",
        "",
    );
}

#[test]
fn score_report_rejects_a_text_score() {
    let source = include_str!("../examples/score-report.ngbl");
    let invalid = source.replace(r#""Cai" to 84"#, r#""Cai" to "84""#);
    let error = compile(&invalid).err().expect("scores must be integers");
    assert!(
        error.to_string().contains("expected integer, found text"),
        "{error}"
    );
}

#[test]
fn displays_both_literal_forms_and_uses_a_lazy_typed_fallback() {
    run(
        r#"let scores = dictionary
    "Ana" to 91
    "Ben" to 78
end dictionary
show scores
show dictionary "Ana" to 91, "Ben" to 78 end
show scores has key "Ben"
show scores has key "Zed"
show lookup "Ana" in scores otherwise quotient(1, 0)
show lookup "Zed" in scores otherwise 0
show lookup "Ben" in scores otherwise 0 + 1
show empty Dictionary of Text to Integer
show lookup -1 in dictionary -1 to true end otherwise false
show dictionary 1 to "a\n\"b\\c", 2 to "雪" end dictionary"#,
        "{\"Ana\" to 91, \"Ben\" to 78}\n{\"Ana\" to 91, \"Ben\" to 78}\ntrue\nfalse\n91\n0\n79\n{}\ntrue\n{1 to \"a\\n\\\"b\\\\c\", 2 to \"雪\"}\n",
        "",
    );
}

#[test]
fn preserves_copy_and_loop_snapshots_and_reinserts_at_the_end() {
    run(
        r#"let scores = dictionary "Ana" to 91, "Ben" to 78 end
var roster = scores
set roster to roster adding "Cai" as 85
set roster to roster changing "Ana" to 95
show roster
set roster to roster removing "Ben" adding "Ben" as 80
for each name, score in roster
    show name
    show score
    set roster to roster removing name
end for
show roster
show scores"#,
        "{\"Ana\" to 95, \"Ben\" to 78, \"Cai\" to 85}\nAna\n95\nCai\n85\nBen\n80\n{}\n{\"Ana\" to 91, \"Ben\" to 78}\n",
        "",
    );
}

#[test]
fn removing_a_text_key_keeps_later_keys_accessible_and_readding_appends() {
    run(
        r#"var scores = dictionary "z" to 1, "a" to 2, "m" to 3, "b" to 4 end
set scores to scores removing "a"
show scores has key "a"
show lookup "a" in scores otherwise -1
show scores has key "b"
show lookup "b" in scores otherwise quotient(1, 0)
set scores to scores changing "m" to 30
set scores to scores adding "a" as 20
show scores
for each name, score in scores
    show name
    show lookup name in scores otherwise -1
end"#,
        "false\n-1\ntrue\n4\n{\"z\" to 1, \"m\" to 30, \"b\" to 4, \"a\" to 20}\nz\n1\nm\n30\nb\n4\na\n20\n",
        "",
    );
}

#[test]
fn integer_keys_and_list_values_keep_their_snapshots_across_removals() {
    run(
        r#"function revised(groups: Dictionary of Integer to List of Text) returns Dictionary of Integer to List of Text
    var copy = groups
    set copy to copy removing -1
    set copy to copy changing 0 to ((lookup 7 in copy otherwise ["missing"]) adding "new")
    return copy adding -1 as ["last"]
end
let original = dictionary -1 to ["first"], 0 to ["middle"], 7 to ["end"] end
var groups = revised(original)
for each key, names in groups
    show key
    show names
    if key is 0
        set groups to groups removing 7
        set groups to groups changing -1 to ["changed"]
    end
end
show groups has key 7
show lookup -1 in groups otherwise ["missing"]
show original"#,
        "0\n[\"end\", \"new\"]\n7\n[\"end\"]\n-1\n[\"last\"]\nfalse\n[\"changed\"]\n{-1 to [\"first\"], 0 to [\"middle\"], 7 to [\"end\"]}\n",
        "",
    );
}

#[test]
fn a_later_missing_key_fails_before_the_next_pipeline_stage_starts() {
    run(
        r#"let scores = dictionary 1 to 5 end
show from n in [1, 2]
    keep where (lookup n in scores otherwise quotient(1, 0)) > 0
    transform each n + 9223372036854775807
end"#,
        "",
        "runtime error at 3:46: division by zero\n",
    );
}

#[test]
fn passes_list_valued_dictionaries_through_functions() {
    run(
        r#"function updated(d: Dictionary of Integer to List of Integer) returns Dictionary of Integer to List of Integer
    return d changing 2 to [3, 4]
end function
var d = empty Dictionary of Integer to List of Integer
set d to d adding 1 + 1 as [1]
let next = updated(d)
show d
show next
show lookup 2 in next otherwise []
for each k, v in next
    show k
    show v
end"#,
        "{2 to [1]}\n{2 to [3, 4]}\n[3, 4]\n2\n[3, 4]\n",
        "",
    );
}

#[test]
fn contextual_words_can_still_name_bindings_and_functions() {
    run(
        r#"let dictionary = 5
show dictionary
let key = "Ana"
let empty = 1
let otherwise = 2
let has = 3
let adding = 4
let changing = 5
let removing = 6
let as = 7
function lookup(n: Integer) returns Integer
    return n
end
show lookup(dictionary - 1)
show lookup key in dictionary key to as end otherwise empty
show dictionary - 2"#,
        "5\n4\n7\n3\n",
        "",
    );
}

#[test]
fn reports_duplicate_literal_at_second_key_and_identifies_first() {
    for (first, second) in [
        ("\"Ana\"", "\"Ana\""),
        ("01", "1"),
        ("-2", "-02"),
        ("-0", "0"),
    ] {
        let source = format!("show dictionary\n {first} to 1\n {second} to 2\nend");
        let error = compile(&source).err().expect("duplicate key");
        assert_eq!((error.position().line, error.position().column), (3, 2));
        assert!(error.to_string().contains("2:2"), "{error}");
    }
}

#[test]
fn reports_computed_collisions_and_invalid_updates_at_the_operation() {
    run(
        "show dictionary\n 1 to true\n 2 - 1 to false\nend",
        "",
        "runtime error at 3:4: key 1 is already in the dictionary\n",
    );
    for (operation, message) in [
        (
            "adding \"A\" as 2",
            "key \"A\" is already in the dictionary",
        ),
        ("changing \"B\" to 2", "key \"B\" is not in the dictionary"),
        ("removing \"B\"", "key \"B\" is not in the dictionary"),
    ] {
        run(
            &format!("let d = dictionary \"A\" to 1 end\nshow d {operation}"),
            "",
            &format!("runtime error at 2:8: {message}\n"),
        );
    }
}

#[test]
fn rejects_invalid_types_scopes_and_syntax_before_codegen() {
    let prefix = "let d = dictionary 1 to true end\n";
    assert!(compile(prefix).is_ok());
    for invalid in [
        "show dictionary true to 1 end",
        "show dictionary [] to 1 end",
        "show dictionary 1 to d end",
        "show dictionary 1 to true, 2 to 5 end",
        "show dictionary 1 to 3, \"a\" to 5 end",
        "show empty Dictionary of Boolean to Integer",
        "show empty Dictionary of Text to Dictionary of Text to Integer",
        "show lookup 1 in d otherwise 2",
        "show lookup 1 in d otherwise missing",
        "show lookup 1 in d",
        "show lookup \"a\" in d otherwise false",
        "show d has key true",
        "show d changing 1 to 3",
        "show d adding true as true",
        "show d removing \"a\"",
        "show d is d",
        "set d to d removing 1",
        "var copy = d\nset copy to dictionary 1 to 2 end",
        "for each k in d\nend",
        "for each k, v in [1]\nend",
        "for each k, k in d\nend",
        "for each k, v in d\n set v to true\nend",
        "for each k, v in d\nend\nshow k",
        "for each d, v in d\nend",
        "show dictionary 1 to 3 end if",
        "show dictionary 1 to 2 3 to 4 end",
        "show dictionary\nend",
        "show dictionary 1 to 1",
        "show dictionary 1 to 2, end",
        "show dictionary 1 as 4 end",
    ] {
        assert!(compile(&format!("{prefix}{invalid}")).is_err(), "{invalid}");
    }
}

#[test]
fn contextual_names_work_as_operands_of_dictionary_operations() {
    run(
        r#"var dictionary = dictionary "a" to 2 end
set dictionary to dictionary changing "a" to 3
let lookup = 4
show lookup + lookup "a" in dictionary otherwise 0
show dictionary"#,
        "7\n{\"a\" to 3}\n",
        "",
    );
}

#[test]
fn bounds_dictionary_nesting_without_exhausting_the_stack() {
    let prefix = "let d = dictionary 1 to 2 end\nshow ";
    let lookup = "lookup 1 in d otherwise ";
    assert!(compile(&format!("{prefix}{}0", lookup.repeat(127))).is_ok());
    for source in [
        format!("{prefix}{}0", lookup.repeat(128)),
        format!("{prefix}d{}", " removing 1".repeat(128)),
        format!(
            "show {}0{}",
            "dictionary 1 to ".repeat(128),
            " end".repeat(128)
        ),
    ] {
        let error = compile(&source).err().expect("excessive nesting");
        assert!(error.to_string().contains("nesting"), "{error}");
    }
}

#[test]
fn distinguishes_computed_keys_from_chained_updates_on_contextual_names() {
    run(
        r#"let changing = 3
var dictionary = dictionary changing + 1 to "old" end
set dictionary to dictionary adding 5 as "second" changing 4 to "new"
show lookup changing + 1 in dictionary otherwise "missing"
show dictionary"#,
        "new\n{4 to \"new\", 5 to \"second\"}\n",
        "",
    );
}

#[test]
fn updates_evaluate_keys_and_values_against_the_dictionary_before_the_change() {
    run(
        r#"var links = dictionary 1 to 2, 2 to 5 end
let before = links
set links to links adding lookup 2 in links otherwise 0 as lookup 1 in links otherwise 0
show links
set links to links changing 1 to 10 adding 7 as lookup 1 in links otherwise 0
show links
set links to links removing lookup 7 in links otherwise 0
show links
show before
"#,
        "{1 to 2, 2 to 5, 5 to 2}\n{1 to 10, 2 to 5, 5 to 2, 7 to 2}\n{1 to 10, 5 to 2, 7 to 2}\n{1 to 2, 2 to 5}\n",
        "",
    );
    run(
        "var links = dictionary 1 to 2 end\nset links to links changing 9 to quotient(1, 0)\n",
        "",
        "runtime error at 2:34: division by zero\n",
    );
}

#[test]
fn loops_keep_their_snapshot_when_a_nested_block_updates_the_source() {
    run(
        r#"var scores = dictionary "Ana" to 1, "Ben" to 2 end
for each name, score in scores
    for each other, points in scores
        if score is points
            set scores to scores changing name to score * 10
        end if
    end for
    show lookup name in scores otherwise 0
end for
show scores
var values = [1, 2]
for each value in values
    while length of values > 1
        set values to [value]
    end while
    show values
end for
"#,
        "10\n20\n{\"Ana\" to 10, \"Ben\" to 20}\n[1]\n[1]\n",
        "",
    );
}

#[test]
fn functions_leave_the_callers_collections_unchanged() {
    run(
        r#"function doubled(scores: Dictionary of Text to Integer) returns Dictionary of Text to Integer
    var result = scores
    for each name, score in scores
        set result to result changing name to score * 2
    end for
    return result
end function
function unchanged(scores: Dictionary of Text to Integer) returns Dictionary of Text to Integer
    return scores
end function
function first_group(groups: Dictionary of Text to List of Integer) returns List of Integer
    for each name, members in groups
        return members
    end for
    return []
end function
function own_list(values: List of Integer) returns List of Integer
    let kept = from value in values
        keep where value > 1
    end from
    for each value in kept
        if value is 3
            return kept
        end if
    end for
    return values
end function
function count_down(values: List of Integer, rounds: Integer) returns Integer
    if rounds is 0
        return length of values
    end if
    return count_down(values, rounds - 1) + length of values
end function
function joined(left: List of Integer, right: List of Integer) returns Integer
    return length of left + length of right
end function
var scores = dictionary "Ana" to 1, "Ben" to 2 end
show doubled(scores)
show scores
set scores to doubled(scores)
show scores
set scores to unchanged(scores) adding "Cai" as 3
show scores
show first_group(dictionary "a" to [4, 5] end)
let values = [1, 2, 3]
show own_list(values)
show own_list([1, 2])
show values
show count_down(values, 3)
show joined(values, values)
show joined(own_list(values), [])
"#,
        "{\"Ana\" to 2, \"Ben\" to 4}\n{\"Ana\" to 1, \"Ben\" to 2}\n{\"Ana\" to 2, \"Ben\" to 4}\n{\"Ana\" to 2, \"Ben\" to 4, \"Cai\" to 3}\n[4, 5]\n[2, 3]\n[1, 2]\n[1, 2, 3]\n12\n6\n2\n",
        "",
    );
}

#[test]
fn runs_the_frequency_counting_example_verbatim() {
    run(
        include_str!("../examples/frequency-counting.ngbl"),
        "{72 to 3, 91 to 2, 84 to 1}\n{}\n",
        "",
    );
}
