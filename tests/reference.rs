use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use langible::compile;

const REFERENCE: &str = include_str!("../docs/reference/language.md");

struct ExampleDirectory(PathBuf);

impl ExampleDirectory {
    fn new() -> Self {
        let path = env::temp_dir().join(format!("langible-reference-{}", std::process::id()));
        fs::create_dir(&path).expect("the reference test directory can be created");
        Self(path)
    }
}

impl Drop for ExampleDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the reference test directory can be removed");
    }
}

fn read_fence<'a>(
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
    fence: &str,
    opening: usize,
) -> String {
    let mut body = String::new();
    for (_, line) in lines {
        if line
            .trim()
            .strip_prefix(fence)
            .is_some_and(|suffix| suffix.bytes().all(|byte| byte == b'`'))
        {
            return body;
        }
        body.push_str(line);
        body.push('\n');
    }
    panic!("language reference line {opening}: unclosed code fence");
}

fn invoke(directory: &ExampleDirectory, opening: usize, source: &str, command: &str) -> String {
    let path = directory.0.join(format!("line-{opening}.ngbl"));
    fs::write(&path, source).expect("the example program can be written");
    let output = Command::new(env!("CARGO_BIN_EXE_langible"))
        .env("LANGIBLE_NO_CACHE", "1")
        .arg(command)
        .arg(path)
        .output()
        .expect("langible can be started");
    let stderr = String::from_utf8(output.stderr).expect("standard error is UTF-8");
    assert!(
        output.status.success(),
        "language reference line {opening}: langible {command} failed: {stderr}"
    );
    assert!(
        stderr.is_empty(),
        "language reference line {opening}: unexpected standard error: {stderr}"
    );
    String::from_utf8(output.stdout).expect("standard output is UTF-8")
}

fn check_program(opening: usize, source: &str) {
    if let Err(error) = compile(source) {
        let position = error.position();
        panic!(
            "language reference line {opening}: example failed to check at {}:{}: {error}",
            position.line, position.column
        );
    }
}

#[test]
fn reference_programs_match_their_documented_behavior() {
    let mut lines = REFERENCE.lines().enumerate().peekable();
    let mut examples = 0;
    let mut directory = None;
    while let Some((index, line)) = lines.next() {
        let opening = index + 1;
        let line = line.trim();
        if !line.starts_with("```") {
            continue;
        }
        let info = line.trim_start_matches('`');
        let fence = &line[..line.len() - info.len()];
        let source = read_fence(&mut lines, fence, opening);
        let mut info = info.split_whitespace();
        if info.next() != Some("ngbl") {
            continue;
        }
        examples += 1;
        match (info.next(), info.next()) {
            (None, None) => check_program(opening, &source),
            (Some("file"), Some(name)) => {
                check_program(opening, &source);
                let directory = directory.get_or_insert_with(ExampleDirectory::new);
                fs::write(directory.0.join(name), source).expect("the used file can be written");
                continue;
            }
            (Some("start"), None) => {
                let directory = directory.get_or_insert_with(ExampleDirectory::new);
                invoke(directory, opening, &source, "check");
            }
            (Some("fails"), None) => {
                assert!(
                    compile(&source).is_err(),
                    "language reference line {opening}: example marked 'fails' passed check"
                );
                continue;
            }
            _ => panic!(
                "language reference line {opening}: expected 'ngbl', 'ngbl fails', 'ngbl file <name>', or 'ngbl start'"
            ),
        }

        while lines.peek().is_some_and(|(_, line)| line.trim().is_empty()) {
            lines.next();
        }
        if matches!(lines.peek(), Some((_, line)) if line.trim() == "```text") {
            let (index, _) = lines.next().expect("the output fence was just found");
            let expected = read_fence(&mut lines, "```", index + 1);
            let directory = directory.get_or_insert_with(ExampleDirectory::new);
            assert_eq!(
                invoke(directory, opening, &source, "run"),
                expected,
                "language reference line {opening}: unexpected standard output"
            );
        }
    }
    assert!(examples > 0, "the reference must contain Langible programs");
}
