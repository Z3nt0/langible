use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::thread;

use langible::{FileError, SourceFiles, compile, compile_files};

#[derive(Default)]
struct Sources {
    files: HashMap<String, String>,
    reads: RefCell<Vec<String>>,
}

impl Sources {
    fn new<const N: usize>(files: [(&str, &str); N]) -> Self {
        Self {
            files: files
                .map(|(name, source)| (name.to_owned(), source.to_owned()))
                .into(),
            reads: RefCell::default(),
        }
    }
}

impl SourceFiles for Sources {
    type Identity = String;

    fn identify(&self, file: Option<&str>) -> io::Result<String> {
        let name = file.unwrap_or("report.ngbl");
        if file.is_some() && !self.files.contains_key(name) {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(name.to_lowercase())
    }

    fn read(&self, file: &str) -> io::Result<String> {
        self.reads.borrow_mut().push(file.to_owned());
        Ok(self.files[file].clone())
    }
}

fn compiled(start: &str, sources: &Sources) -> Result<String, FileError> {
    compile_files("report.ngbl", start.to_owned(), sources)
        .map(|program| program.rust_source().to_owned())
}

#[test]
fn a_program_without_use_lines_compiles_as_one_source_and_reads_nothing() {
    let source =
        "function f(n: Integer) returns Integer\n    return n + 1\nend function\nshow f(1)\n";
    let sources = Sources::default();
    let expected = compile(source).map(|program| program.rust_source().to_owned());
    assert_eq!(
        compiled(source, &sources).ok(),
        Some(expected.expect("the program is accepted"))
    );
    assert!(sources.reads.borrow().is_empty());
}

#[test]
fn each_file_is_read_once() {
    let sources = Sources::new([
        ("a.ngbl", "use Box from \"shared.ngbl\"\n"),
        ("b.ngbl", "use Box from \"./shared.ngbl\"\n"),
        ("shared.ngbl", "record Box\n    size: Integer\nend record\n"),
    ]);
    compiled(
        "use Box from \"shared.ngbl\"\nshow Box(size: 1)\n",
        &sources,
    )
    .map_err(|error| error.to_string())
    .expect("one shared file is accepted");
    assert_eq!(*sources.reads.borrow(), ["shared.ngbl"]);
    let error = compiled("use a from \"a.ngbl\"\nuse b from \"b.ngbl\"\n", &sources)
        .expect_err("used names are not passed on");
    assert_eq!(error.file(), None);
    assert_eq!(
        *sources.reads.borrow(),
        ["shared.ngbl", "a.ngbl", "shared.ngbl", "b.ngbl"]
    );
}

#[test]
fn an_error_carries_its_file_and_text() {
    let broken = "function f() returns Integer\n    return true\nend function\n";
    let sources = Sources::new([("parts/a.ngbl", broken)]);
    let error = compiled("use f from \"parts/a.ngbl\"\n", &sources).expect_err("a type error");
    assert_eq!(error.file(), Some("parts/a.ngbl"));
    assert_eq!(error.source_text(), broken);
    assert_eq!(error.diagnostic().position().line, 2);
    assert_eq!(error.to_string(), "expected integer, found boolean");

    let start = "use g from \"parts/a.ngbl\"\nshow 1";
    let error = compiled(start, &Sources::new([("parts/a.ngbl", "")])).expect_err("no such name");
    assert_eq!(error.file(), None);
    assert_eq!(error.source_text(), start);
}

#[test]
fn one_source_text_has_no_files_to_use() {
    for (source, line, column, message) in [
        (
            "use a from \"people.ngbl\"\nshow a()\n",
            1,
            12,
            "cannot find file 'people.ngbl'",
        ),
        (
            "use a from \"people.ngbl\"\nshow\n",
            2,
            5,
            "expected a text literal or name, or a numeric/list expression",
        ),
    ] {
        let error = compile(source).err().expect("the source is rejected");
        assert_eq!(error.to_string(), message);
        assert_eq!(
            (error.position().line, error.position().column),
            (line, column)
        );
    }
}

#[test]
fn a_long_chain_of_files_does_not_use_a_stack_level_per_file() {
    const FILES: usize = 5000;
    let mut sources = Sources::default();
    for index in 1..FILES {
        let next = index + 1;
        sources.files.insert(
            format!("f{index}.ngbl"),
            format!(
                "use g{next} from \"f{next}.ngbl\"\nfunction g{index}() returns Integer\n    return g{next}()\nend function\n"
            ),
        );
    }
    sources.files.insert(
        format!("f{FILES}.ngbl"),
        format!("function g{FILES}() returns Integer\n    return 1\nend function\n"),
    );
    thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            compiled("use g1 from \"f1.ngbl\"\nshow g1()\n", &sources)
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
        .expect("start a thread with a small stack")
        .join()
        .expect("the chain fits the stack")
        .expect("the chain is accepted");
}
