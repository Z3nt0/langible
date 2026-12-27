use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "langible-test-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a test directory can be created");
        Self(path)
    }

    fn source(&self, text: &str) -> PathBuf {
        let path = self.0.join("source & café.ngbl");
        fs::write(&path, text).expect("the fixture can be written");
        path
    }

    fn executable(&self, name: &str) -> PathBuf {
        self.0
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the test directory can be removed");
    }
}

fn compiler() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_langible"));
    command.env("LANGIBLE_NO_CACHE", "1");
    command
}

fn invoke(mode: &str, path: &Path) -> Output {
    compiler()
        .arg(mode)
        .arg(path)
        .output()
        .expect("the compiler process can be started")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("diagnostics are UTF-8")
}

#[test]
fn runs_unicode_text_bindings_and_updates() {
    let directory = TestDirectory::new();
    let source = directory.source(
        "let greeting = \"Hello, 世界!\"\nvar message = \"Before\"\nshow message\nset message to greeting\nshow message\nshow greeting\n",
    );
    let output = invoke("run", &source);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        output.stdout,
        "Before\nHello, 世界!\nHello, 世界!\n".as_bytes()
    );
    assert!(output.stderr.is_empty(), "{}", stderr(&output));
    assert_eq!(
        fs::read_dir(&directory.0)
            .expect("directory is readable")
            .count(),
        1
    );
}

#[test]
fn builds_an_independent_executable_without_running_it() {
    let directory = TestDirectory::new();
    let source = directory.source("show \"Native output\"\n");
    let executable = directory.executable("native & café");
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("the compiler can be started");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(executable.is_file());
    fs::remove_file(&source).expect("the test source can be removed");
    let native = Command::new(&executable)
        .env("PATH", "")
        .output()
        .expect("the independent binary can run");
    assert!(native.status.success());
    assert_eq!(native.stdout, b"Native output\n");
    assert!(native.stderr.is_empty());
    assert_eq!(
        fs::read_dir(&directory.0)
            .expect("directory is readable")
            .count(),
        1
    );
}

#[cfg(all(target_arch = "x86_64", windows, target_env = "gnu"))]
#[test]
fn built_programs_keep_a_two_mebibyte_main_stack() {
    let directory = TestDirectory::new();
    let source = directory.source("show 1\n");
    let output = invoke("build", &source);
    assert!(output.status.success(), "{}", stderr(&output));
    let image = fs::read(directory.executable("source & café")).expect("the binary is readable");
    let number = |start: usize, length: usize| {
        image[start..start + length]
            .iter()
            .rev()
            .fold(0_usize, |value, byte| value << 8 | usize::from(*byte))
    };
    let pe_header = number(0x3c, 4);
    assert_eq!(&image[pe_header..pe_header + 4], b"PE\0\0");
    let optional_header = pe_header + 24;
    assert_eq!(number(optional_header + 72, 8), 2 * 1024 * 1024);
}

#[test]
fn checks_without_a_native_toolchain() {
    let directory = TestDirectory::new();
    let source = directory.source("let message = \"checked\"\nshow message\n");
    let output = compiler()
        .arg("check")
        .arg(&source)
        .env("PATH", "")
        .output()
        .expect("the compiler can be started");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
    assert_eq!(
        fs::read_dir(&directory.0)
            .expect("directory is readable")
            .count(),
        1
    );
}

#[test]
fn rejects_invalid_programs_before_invoking_the_backend() {
    let cases = [
        (
            "let name = \"a\"\nset name to \"b\"",
            "cannot update immutable binding",
        ),
        ("set missing to \"a\"", "unknown name"),
        ("show missing", "unknown name"),
        ("let name = \"a\"\nvar name = \"b\"", "already declared"),
        ("var name = \"a\"\nname = \"b\"", "use 'set'"),
        ("let show = \"a\"", "reserved word"),
        ("show \"unterminated", "unterminated text literal"),
        ("show \"line\nbreak\"", "line break in text literal"),
        (r#"show "bad\q""#, "unknown text escape"),
        ("show \"a\" show \"b\"", "expected a newline"),
        ("let name \"a\"", "expected '='"),
        ("set name = \"a\"", "expected 'to'"),
        ("show", "expected a text literal or name"),
        ("show 4.2", "fractional numbers"),
        ("end", "unexpected 'end'"),
    ];
    for (text, expected) in cases {
        let directory = TestDirectory::new();
        let source = directory.source(text);
        let executable = directory.executable("rejected");
        let output = compiler()
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .env("PATH", "")
            .output()
            .expect("the compiler can be started");
        assert_eq!(output.status.code(), Some(1), "{text}: {}", stderr(&output));
        assert!(
            stderr(&output).contains(expected),
            "{text}: {}",
            stderr(&output)
        );
        assert!(stderr(&output).starts_with(&format!("{}:", source.display())));
        assert!(output.stdout.is_empty());
        assert!(!executable.exists());
        assert_eq!(
            fs::read_dir(&directory.0)
                .expect("directory is readable")
                .count(),
            1
        );
    }
}

#[test]
fn reports_character_columns_and_crlf_line_numbers() {
    let directory = TestDirectory::new();
    let source = directory.source("show \"é\" extra\r\n");
    let output = invoke("check", &source);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(":1:10: error:"),
        "{}",
        stderr(&output)
    );
    fs::write(&source, "let text = \"é\"\r\nshow missing\r\n").expect("the source can be replaced");
    let output = invoke("check", &source);
    assert!(
        stderr(&output).contains(":2:6: error:"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn accepts_bom_crlf_escapes_and_no_final_newline() {
    let directory = TestDirectory::new();
    let source = directory
        .source("\u{feff}\r\n\tshow \"quote: \\\" slash: \\\\ tab:\\tline:\\n\"\r\nshow \"\"");
    let output = invoke("run", &source);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(output.stdout, b"quote: \" slash: \\ tab:\tline:\n\n\n");
}

#[test]
fn treats_rust_looking_source_as_text() {
    let directory = TestDirectory::new();
    let source = directory.source(r#"show "\"); std::process::exit(99); //""#);
    let output = invoke("run", &source);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(output.stdout, b"\"); std::process::exit(99); //\n");
}

#[test]
fn refuses_to_overwrite_existing_output_or_source() {
    let directory = TestDirectory::new();
    let original = "show \"preserved\"\n";
    let source = directory.source(original);
    let executable = directory.executable("existing");
    fs::write(&executable, b"keep this file").expect("the sentinel can be written");
    for destination in [&executable, &source] {
        let output = compiler()
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(destination)
            .output()
            .expect("the compiler can be started");
        assert_eq!(output.status.code(), Some(1));
        assert!(
            stderr(&output).contains("already exists"),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(
        fs::read(&executable).expect("sentinel is readable"),
        b"keep this file"
    );
    assert_eq!(
        fs::read_to_string(&source).expect("source is readable"),
        original
    );
}

#[test]
fn builds_to_the_default_executable_path() {
    let directory = TestDirectory::new();
    let source = directory.source("show \"default\"");
    let output = invoke("build", &source);
    assert!(output.status.success(), "{}", stderr(&output));
    let executable = source.with_extension(std::env::consts::EXE_EXTENSION);
    let native = Command::new(executable)
        .output()
        .expect("native binary can run");
    assert!(native.status.success());
    assert_eq!(native.stdout, b"default\n");
}

#[test]
fn reports_missing_toolchain_without_leaving_artifacts() {
    let directory = TestDirectory::new();
    let source = directory.source("show \"needs rustc\"");
    let output = compiler()
        .arg("build")
        .arg(&source)
        .env("PATH", "")
        .output()
        .expect("the compiler can be started");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("could not start rustc"),
        "{}",
        stderr(&output)
    );
    assert_eq!(
        fs::read_dir(&directory.0)
            .expect("directory is readable")
            .count(),
        1
    );
}

#[test]
fn reports_backend_failure_without_exposing_generated_source() {
    let directory = TestDirectory::new();
    let source = directory.source("show \"must remain text\"");
    let fake_tools = directory.0.join("tools");
    fs::create_dir(&fake_tools).expect("fake tool directory can be created");
    fs::copy(
        env!("CARGO_BIN_EXE_langible"),
        fake_tools.join(format!("rustc{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the test backend can be copied");
    let output = compiler()
        .arg("build")
        .arg(&source)
        .env("PATH", fake_tools)
        .output()
        .expect("the compiler can be started");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("native compilation failed"),
        "{}",
        stderr(&output)
    );
    assert!(!stderr(&output).contains("must remain text"));
    assert_eq!(
        fs::read_dir(&directory.0)
            .expect("directory is readable")
            .count(),
        2
    );
}

#[test]
fn rejects_invalid_utf8_and_wrong_source_extensions() {
    let directory = TestDirectory::new();
    let source = directory.source("placeholder");
    fs::write(&source, [0xff, 0xfe]).expect("invalid bytes can be written");
    let output = invoke("check", &source);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("UTF-8"), "{}", stderr(&output));
    let output = invoke("check", &directory.0.join("source.txt"));
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains(".ngbl"), "{}", stderr(&output));
}

#[test]
fn provides_help_version_and_usage_errors() {
    for flag in ["--help", "--version"] {
        let output = compiler().arg(flag).output().expect("compiler can run");
        assert!(output.status.success());
        assert!(!output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
    for args in [
        vec![],
        vec!["unknown"],
        vec!["check"],
        vec!["run"],
        vec!["check", "one.ngbl", "extra"],
        vec!["build", "one.ngbl", "extra"],
    ] {
        let output = compiler().args(args).output().expect("compiler can run");
        assert_eq!(output.status.code(), Some(2));
        assert!(stderr(&output).contains("usage:"));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn run_passes_extra_arguments_to_the_program_for_count_checking() {
    let output = compiler()
        .args(["run", "examples/hello.ngbl", "extra"])
        .output()
        .expect("compiler can run");
    assert_eq!(
        stderr(&output),
        "runtime error: this program needs no arguments, but was given 1\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn checks_empty_and_declaration_only_programs() {
    let directory = TestDirectory::new();
    for text in [
        "",
        "\n\t\n",
        "let message = \"unused\"\nvar other = message\n",
    ] {
        let source = directory.source(text);
        let output = invoke("check", &source);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn reports_missing_files_and_output_directories() {
    let directory = TestDirectory::new();
    let missing = directory.0.join("missing.ngbl");
    let output = invoke("check", &missing);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("could not read"));
    let source = directory.source("show \"text\"");
    let output = compiler()
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(directory.0.join("missing").join(OsStr::new("program")))
        .output()
        .expect("compiler can run");
    assert_eq!(output.status.code(), Some(1));
    assert!(!directory.0.join("missing").exists());
}

#[test]
fn every_benchmark_workload_passes_check() {
    let workloads = Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/workloads");
    let mut sources: Vec<PathBuf> = fs::read_dir(&workloads)
        .expect("the workload directory can be read")
        .map(|entry| entry.expect("a workload entry can be read").path())
        .filter(|path| path.extension() == Some(OsStr::new("ngbl")))
        .collect();
    sources.sort();
    assert!(!sources.is_empty());
    for source in sources {
        let output = invoke("check", &source);
        assert!(
            output.status.success(),
            "{} failed check: {}",
            source.display(),
            stderr(&output)
        );
    }
}
