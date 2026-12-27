mod tooling;

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use tooling::{Fixture, assert_output};

fn source(path: &Path) -> String {
    fs::read_to_string(path).expect("read test source")
}

const BEFORE_AFTER: &[(&str, &str)] = &[
    (
        "let scores=[ 72,91 , 84 ]\nlet adjusted = from score in scores\nkeep where score>=80\n        transform each score+5\n\n  end\nshow   adjusted\n",
        "let scores = [72, 91, 84]\nlet adjusted = from score in scores\n    keep where score >= 80\n    transform each score + 5\nend\nshow adjusted\n",
    ),
    (
        "Let scores be dictionary\n  \"Ana\"   to 72\n  \"Ben\" to 91\n  end dictionary .\nfor each name , score in scores\nIf score>=passing_score :\n\nSet qualifying_scores to qualifying_scores adding name as score .\n  Set qualified_count to qualified_count+1.\nEnd .\nend for\n",
        "Let scores be dictionary\n    \"Ana\" to 72\n    \"Ben\" to 91\nend dictionary.\nfor each name, score in scores\n    If score >= passing_score:\n        Set qualifying_scores to qualifying_scores adding name as score.\n        Set qualified_count to qualified_count + 1.\n    End.\nend for\n",
    ),
    (
        "let queue = [1,\n    2]\nlet roads = [\n  \"Harbor\", \"Mill\",\n      \"Quarry\" ]\n",
        "let queue = [1, 2]\nlet roads = [\n    \"Harbor\",\n    \"Mill\",\n    \"Quarry\"\n]\n",
    ),
    (
        "\u{feff}\tshow 01  \r\nshow \"é\\t𝔸\"",
        "show 01\nshow \"é\\t𝔸\"\n",
    ),
    ("\u{feff}  \r\n\t\n \t", ""),
    (
        "\nif true\n\nshow(10+2)*3\n\nelse if false\n\nshow a - - 1\n\nelse\nshow - (2)\n\nend if\n\n\n\nshow [1, 2,]\n\n",
        "if true\n    show (10 + 2) * 3\nelse if false\n    show a - -1\nelse\n    show -(2)\nend if\n\nshow [1, 2,]\n",
    ),
    (
        "function if (score : Integer) returns Integer\nreturn quotient (score,2)\nend\nlet from=[\n ]\nlet dictionary = 8\nshow if (\n dictionary\n)\n",
        "function if(score: Integer) returns Integer\n    return quotient(score, 2)\nend\nlet from = []\nlet dictionary = 8\nshow if(\n    dictionary\n)\n",
    ),
    (
        "function grade (score : Integer) returns Integer\nreturn quotient (score,2)\nend\nlet from=[\n ]\nlet dictionary = 8\nshow grade (\n dictionary)\n",
        "function grade(score: Integer) returns Integer\n    return quotient(score, 2)\nend\nlet from = []\nlet dictionary = 8\nshow grade(\n    dictionary\n)\n",
    ),
    (
        "if not (\n1 is equal to 02)\nLet d be dictionary\n1 to from item in [01,2,]\ntransform each item+1\nend from\nend dictionary.\nshow dictionary 1 to 2,3 to 4 end\nend if\n",
        "if not (\n    1 is equal to 02\n)\n    Let d be dictionary\n        1 to from item in [01, 2,]\n            transform each item + 1\n        end from\n    end dictionary.\n    show dictionary 1 to 2, 3 to 4 end\nend if\n",
    ),
    (
        "show dictionary 1 to [\n1,2],3 to [3] end\nshow (from item in [4,5]\ntransform each item+1\nend from\n)\n",
        "show dictionary 1 to [\n    1,\n    2\n], 3 to [3] end\nshow (from item in [4, 5]\n    transform each item + 1\nend from)\n",
    ),
];

const RECORDS: &[(&str, &str)] = &[
    (
        "record Student\nname :Text\n\n\nmarks: List of  Integer\n  end record\nRead title from argument 1 as Text .\nlet ana=Student (name : title,\n  marks: [91])\nvar ben = Student(\nname:\"Ben\", marks: [\n72 ])\nset name  of ben to name of(ana)\n",
        "record Student\n    name: Text\n\n    marks: List of Integer\nend record\nRead title from argument 1 as Text.\nlet ana = Student(name: title, marks: [91])\nvar ben = Student(\n    name: \"Ben\",\n    marks: [\n        72\n    ]\n)\nset name of ben to name of (ana)\n",
    ),
    (
        "Record Student :\n\nname:Text\n\t\tscore :Integer\n\nEnd .\nLet ana start at Student (name:\"Ana\"\n,score : 91\n) .\nSet score  of ana to score of ana+1 .\nShow score of ana .\n",
        "Record Student:\n    name: Text\n    score: Integer\nEnd.\nLet ana start at Student(name: \"Ana\", score: 91).\nSet score of ana to score of ana + 1.\nShow score of ana.\n",
    ),
    (
        "record Point\nx:Integer\ny:Integer\nend\nfunction furthest (points :List of Point) returns Point\nreturn last item in points\nend\nlet points=[ Point (x:- 1,y:0),Point(\n\nx:(2)\n\n\n,y:quotient (7,2)\n\n) ]\nfor each point in points\nif x of(furthest (points))+5>=0\nshow Point(x : x of point , y:3)\nend\nend\n",
        "record Point\n    x: Integer\n    y: Integer\nend\nfunction furthest(points: List of Point) returns Point\n    return last item in points\nend\nlet points = [Point(x: -1, y: 0), Point(\n    x: (2),\n\n    y: quotient(7, 2)\n)]\nfor each point in points\n    if x of (furthest(points)) + 5 >= 0\n        show Point(x: x of point, y: 3)\n    end\nend\n",
    ),
    (
        "record Odd\nEnd :Integer\nif:Text\nrecord : Boolean\nend\nfunction Record (x :Integer) returns Integer\nreturn x\nend\nlet read=Record (1)\nlet of = [Odd (End:read,if:\"a\",record:true)]\nshow of\n",
        "record Odd\n    End: Integer\n    if: Text\n    record: Boolean\nend\nfunction Record(x: Integer) returns Integer\n    return x\nend\nlet read = Record(1)\nlet of = [Odd(End: read, if: \"a\", record: true)]\nshow of\n",
    ),
    (
        "read  file from argument 01 as  Text\nread cutoff from   argument 2 as Integer\n\n\n\nread scores from file file as Dictionary  of Text to Integer\nRead more from file (\nfile ) as Dictionary of Text to Integer .\nshow scores\n",
        "read file from argument 01 as Text\nread cutoff from argument 2 as Integer\n\nread scores from file file as Dictionary of Text to Integer\nRead more from file (\n    file\n) as Dictionary of Text to Integer.\nshow scores\n",
    ),
];

const RECOVERABLE_ERRORS: &[(&str, &str)] = &[
    (
        "function half(n:Integer) returns Integer or  fails with Odd\nif remainder (n,2) is 1\n\nfail   with Odd(value : n)\nend\nreturn quotient (n,2)\nend\nshow try half (7) otherwise(0-1)\ntry half (\n7) as result\n\nshow result\n\notherwise   as problem\n\nshow problem\nend try\nTry half(8) as result :\nShow result .\nOtherwise :\nShow 0 .\nEnd .\n",
        "function half(n: Integer) returns Integer or fails with Odd\n    if remainder(n, 2) is 1\n        fail with Odd(value: n)\n    end\n    return quotient(n, 2)\nend\nshow try half(7) otherwise (0 - 1)\ntry half(\n    7\n) as result\n    show result\notherwise as problem\n    show problem\nend try\nTry half(8) as result:\n    Show result.\nOtherwise:\n    Show 0.\nEnd.\n",
    ),
    (
        "Function f (n:Integer) returns List of Integer or fails with Low :\nTry g(n,try h (n)  otherwise fail) as list:\nif true\ntry g (1,-2) as other\n\n\notherwise\nfail  with Low(\nvalue:1)\nend\n\n\nreturn list\nend if\nOtherwise as problem :\n\nFail with problem .\nEnd .\nEnd .\n",
        "Function f(n: Integer) returns List of Integer or fails with Low:\n    Try g(n, try h(n) otherwise fail) as list:\n        if true\n            try g(1, -2) as other\n            otherwise\n                fail with Low(\n                    value: 1\n                )\n            end\n\n            return list\n        end if\n    Otherwise as problem:\n        Fail with problem.\n    End.\nEnd.\n",
    ),
    (
        "let a=from n in [1]\ntransform each try f (n) otherwise try f(\nn+1) otherwise - 1\nend\nlet b = dictionary\ntry f (1) otherwise 2 to lookup 1 in d otherwise(3)\nend\nshow try f (\n1,\n2) otherwise [\n3]\n",
        "let a = from n in [1]\n    transform each try f(n) otherwise try f(\n        n + 1\n    ) otherwise -1\nend\nlet b = dictionary\n    try f(1) otherwise 2 to lookup 1 in d otherwise (3)\nend\nshow try f(\n    1,\n    2\n) otherwise [\n    3\n]\n",
    ),
    (
        "function try (fail:Integer) returns Integer\nreturn fail\nend\nlet otherwise=try (1)\nlet fails = fail (2)\nshow try is(3)\nshow try try (1) otherwise fail (2)\nshow try f(1) otherwise (fail)\nshow try of(entry)\nshow lookup try in(d) otherwise otherwise\n",
        "function try(fail: Integer) returns Integer\n    return fail\nend\nlet otherwise = try(1)\nlet fails = fail(2)\nshow try is (3)\nshow try try(1) otherwise fail(2)\nshow try f(1) otherwise (fail)\nshow try of (entry)\nshow lookup try in (d) otherwise otherwise\n",
    ),
];

const USE_LINES: &[(&str, &str)] = &[
    (
        "\n use   Student ,find_student  from\t\"people.ngbl\"\nuse total from \"../shared/./totals.ngbl\"\n\n\n\nlet x=total (1)\n",
        "use Student, find_student from \"people.ngbl\"\nuse total from \"../shared/./totals.ngbl\"\n\nlet x = total(1)\n",
    ),
    (
        "Use Student,find_student from \"people.ngbl\" .\n\n\n\nuse a from \"é 猫.ngbl\"\r\nShow 1 .",
        "Use Student, find_student from \"people.ngbl\".\n\nuse a from \"é 猫.ngbl\"\nShow 1.\n",
    ),
    (
        "use from ,use,Use from \"a.ngbl\"\nlet from=use (Use (from:1))\nshow from\n",
        "use from, use, Use from \"a.ngbl\"\nlet from = use(Use(from: 1))\nshow from\n",
    ),
];

const OWNERSHIP: &[(&str, &str)] = &[
    (
        "function add (change  visitors:List of Text,name :Text) returns Integer\nset visitors to visitors adding name\nreturn length of visitors\nend\nvar visitors=[\"Ana\"]\nshow add (\nchange   visitors\n,\"Ben\")\n",
        "function add(change visitors: List of Text, name: Text) returns Integer\n    set visitors to visitors adding name\n    return length of visitors\nend\nvar visitors = [\"Ana\"]\nshow add(\n    change visitors,\n    \"Ben\"\n)\n",
    ),
    (
        "function change (change:Integer) returns Integer\nreturn change (change-1)\nend\nshow f(change ,change - 1,change -1,change (2),change change , - change)\nshow try f (change visitors) otherwise(1)\n",
        "function change(change: Integer) returns Integer\n    return change(change - 1)\nend\nshow f(change, change - 1, change - 1, change(2), change change, -change)\nshow try f(change visitors) otherwise (1)\n",
    ),
    (
        "resource  record Ticket\nowner:Text\nend   record\nResource record Seat :\nrow:Integer\nEnd .\nfunction redeem (give  ticket:Ticket) returns Text\nlet other=give   ticket\nlet seen =look other\nlet name=owner  of seen\nrelease   other\nreturn name\nend\nvar ticket=Ticket (owner:\"Ana\")\nLet seen be look  ticket .\nset ticket to give  ticket\nshow redeem(\ngive  ticket )\nSet ticket to Ticket(owner : \"Ben\") .\nRelease  ticket .\n",
        "resource record Ticket\n    owner: Text\nend record\nResource record Seat:\n    row: Integer\nEnd.\nfunction redeem(give ticket: Ticket) returns Text\n    let other = give ticket\n    let seen = look other\n    let name = owner of seen\n    release other\n    return name\nend\nvar ticket = Ticket(owner: \"Ana\")\nLet seen be look ticket.\nset ticket to give ticket\nshow redeem(\n    give ticket\n)\nSet ticket to Ticket(owner: \"Ben\").\nRelease ticket.\n",
    ),
    (
        "function give (look:Integer) returns Integer\nreturn give (look-1)\nend\nlet release=give (1)\nlet resource = look -1\nlet other=give\nset other to look\n",
        "function give(look: Integer) returns Integer\n    return give(look - 1)\nend\nlet release = give(1)\nlet resource = look - 1\nlet other = give\nset other to look\n",
    ),
];

fn assert_formats(cases: &[(&str, &str)]) {
    let fixture = Fixture::new();
    for &(before, after) in cases {
        let path = fixture.write("source.ngbl", before);
        let output = fixture.invoke(&["format", "source.ngbl"]);
        assert_output(output, 0, "", "");
        assert_eq!(source(&path), after, "{before}");
        assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
        assert_eq!(source(&path), after);
        assert_output(
            fixture.invoke(&["format", "source.ngbl", "--check"]),
            0,
            "",
            "",
        );
    }
}

#[test]
fn formats_the_specimens_and_reaches_a_fixed_point() {
    assert_formats(BEFORE_AFTER);
}

#[test]
fn lays_out_records_and_read_statements() {
    assert_formats(RECORDS);
}

#[test]
fn lays_out_recoverable_errors() {
    assert_formats(RECOVERABLE_ERRORS);
}

#[test]
fn ownership_marks_have_the_documented_layout() {
    assert_formats(OWNERSHIP);
}

#[test]
fn lays_out_use_lines() {
    assert_formats(USE_LINES);
}

#[test]
fn formatting_reads_and_changes_only_the_named_file() {
    let fixture = Fixture::new();
    let used = fixture.write("people.ngbl", "function a() returns   Integer\n");
    let start = fixture.write(
        "report.ngbl",
        "use a from \"people.ngbl\"\nuse b from \"missing.ngbl\"\nshow   a()\n",
    );
    assert_output(
        fixture.invoke(&["format", "report.ngbl", "--check"]),
        1,
        "report.ngbl\n",
        "",
    );
    assert_output(fixture.invoke(&["format", "report.ngbl"]), 0, "", "");
    assert_eq!(
        source(&start),
        "use a from \"people.ngbl\"\nuse b from \"missing.ngbl\"\nshow a()\n"
    );
    assert_eq!(source(&used), "function a() returns   Integer\n");
}

#[test]
fn malformed_use_lines_leave_the_file_unchanged() {
    let fixture = Fixture::new();
    for (text, expected) in [
        (
            "use a,\nb from \"people.ngbl\"\n",
            "1:7: error: expected the names to use before 'from'",
        ),
        (
            "use a from \"people.txt\"\n",
            "1:12: error: a used file must have the .ngbl extension",
        ),
        (
            "show   1\nuse a from \"people.ngbl\"\n",
            "2:1: error: 'use' lines must come before every other statement",
        ),
    ] {
        let path = fixture.write("report.ngbl", text);
        let message = format!("report.ngbl:{expected}\n");
        for command in ["format", "check"] {
            assert_output(fixture.invoke(&[command, "report.ngbl"]), 1, "", &message);
        }
        assert_eq!(source(&path), text);
    }
}

#[test]
fn check_prints_only_the_path_and_preserves_the_file() {
    let fixture = Fixture::new();
    let path = fixture.write("source café.ngbl", "show    1");
    assert_output(
        fixture.invoke(&["format", "source café.ngbl", "--check"]),
        1,
        "source café.ngbl\n",
        "",
    );
    assert_eq!(source(&path), "show    1");
}

#[test]
fn canonical_file_is_not_replaced() {
    let fixture = Fixture::new();
    let path = fixture.write("source.ngbl", "show 1\n");
    let alias = fixture.path("alias.ngbl");
    fs::hard_link(&path, &alias).expect("create hard link to fixture");
    assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
    fs::write(path, "show 2\n").expect("update fixture");
    assert_eq!(source(&alias), "show 2\n");
}

#[cfg(windows)]
#[test]
fn read_only_file_is_reported_and_leaves_no_temporary_file() {
    let fixture = Fixture::new();
    let path = fixture.write("source.ngbl", "show   1\n");
    let writable = fs::metadata(&path).expect("get file mode").permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).expect("make fixture read-only");
    let output = fixture.invoke(&["format", "source.ngbl"]);
    let still_read_only = fs::metadata(&path)
        .expect("get file mode")
        .permissions()
        .readonly();
    fs::set_permissions(&path, writable).expect("make fixture writable");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).starts_with("could not rewrite 'source.ngbl':")
    );
    assert!(still_read_only);
    assert_eq!(source(&path), "show   1\n");
    let entries = fs::read_dir(fixture.path("")).expect("list fixture directory");
    assert_eq!(entries.count(), 1);
}

#[test]
fn reports_the_existing_parse_error_without_writing() {
    let fixture = Fixture::new();
    for before in ["show [1,\n", "show 1\n# note\n"] {
        let path = fixture.write("source.ngbl", before);
        let human = fixture.invoke(&["check", "source.ngbl"]);
        assert_eq!(human.status.code(), Some(1));
        assert_output(
            fixture.invoke(&["format", "source.ngbl"]),
            1,
            "",
            str::from_utf8(&human.stderr).expect("human diagnostics are UTF-8"),
        );
        assert_eq!(source(&path), before);
    }
}

#[test]
fn formats_a_file_with_a_type_error() {
    let fixture = Fixture::new();
    let path = fixture.write("source.ngbl", "show 1+\"text\"\n");
    let before = fixture.invoke(&["check", "source.ngbl"]);
    assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
    assert_eq!(source(&path), "show 1 + \"text\"\n");
    let after = fixture.invoke(&["check", "source.ngbl"]);
    assert_eq!(before.status.code(), Some(1));
    assert_eq!(after.status.code(), Some(1));
    let message = |output| {
        String::from_utf8(output)
            .expect("human diagnostics are UTF-8")
            .split_once(": error: ")
            .expect("position precedes the message")
            .1
            .to_owned()
    };
    assert_eq!(message(before.stderr), message(after.stderr));
}

#[test]
fn canonicalizes_deformed_examples_and_benchmark_sources() {
    let fixture = Fixture::new();
    for directory in ["examples", "examples/roster", "benches/workloads"] {
        for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(directory))
            .expect("enumerate checked-in programs")
        {
            let path = entry.expect("read program entry").path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("ngbl") {
                continue;
            }
            let canonical = source(&path);
            let fixture_path = fixture.write("source.ngbl", &canonical);
            assert_output(
                fixture.invoke(&["format", "source.ngbl", "--check"]),
                0,
                "",
                "",
            );
            let deformed: String = canonical
                .lines()
                .map(|line| format!("\t{} \t\r\n", line.trim_start()))
                .collect();
            fs::write(&fixture_path, deformed).expect("deform fixture");
            assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
            assert_eq!(source(&fixture_path), canonical, "{}", path.display());
            assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
            assert_eq!(source(&fixture_path), canonical, "{}", path.display());
        }
    }
}

#[test]
fn formatted_program_has_the_same_native_output() {
    let fixture = Fixture::new();
    let input = "let data=[\n 1, 2, 3,]\nlet result=from item in data\ntransform each item*2\nend from\nshow result\n";
    fixture.write("source.ngbl", input);
    assert_output(
        fixture.invoke(&["run", "source.ngbl"]),
        0,
        "[2, 4, 6]\n",
        "",
    );
    assert_output(fixture.invoke(&["format", "source.ngbl"]), 0, "", "");
    assert_output(
        fixture.invoke(&["run", "source.ngbl"]),
        0,
        "[2, 4, 6]\n",
        "",
    );
}

#[test]
fn formatter_argument_and_read_failures_use_standard_error() {
    let fixture = Fixture::new();
    for (args, code, message) in [
        (&["format"][..], 2, "usage:"),
        (&["format", "source.ngbl", "--unknown"][..], 2, "usage:"),
        (
            &["format", "source.txt"][..],
            1,
            "must use the .ngbl extension",
        ),
        (
            &["format", "missing.ngbl"][..],
            1,
            "could not read 'missing.ngbl'",
        ),
    ] {
        let output = fixture.invoke(args);
        assert_eq!(output.status.code(), Some(code));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
    }
}

#[cfg(unix)]
#[test]
fn rewriting_through_a_symbolic_link_preserves_the_link_and_mode() {
    let fixture = Fixture::new();
    let target = fixture.write("target.ngbl", "show   1");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).expect("set fixture mode");
    let link = fixture.path("link.ngbl");
    symlink("target.ngbl", &link).expect("create relative symlink");
    assert_output(fixture.invoke(&["format", "link.ngbl"]), 0, "", "");
    assert_eq!(
        fs::read_link(link).expect("read symbolic link"),
        Path::new("target.ngbl")
    );
    assert_eq!(
        fs::metadata(&target)
            .expect("get file mode")
            .permissions()
            .mode()
            & 0o777,
        0o640
    );
    assert_eq!(source(&target), "show 1\n");
}
