use std::env;
use std::fs;
use std::io::{self, Write};
use std::panic::catch_unwind;
use std::process;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use langible::{Diagnostic, FormatError, compile, format_source};

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        n ^ (n >> 31)
    }

    fn index(&mut self, len: usize) -> usize {
        (self.next() % len as u64) as usize
    }

    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        choices[self.index(choices.len())]
    }
}

fn characters(rng: &mut SplitMix64) -> String {
    let mut source = rng
        .pick(&["", "\u{feff}", "show ", "show \"", "let x = \""])
        .to_owned();
    for _ in 0..rng.index(128) {
        match rng.index(4) {
            0 => source.push(char::from(rng.next() as u8)),
            1 => source.push(char::from_u32(rng.index(0x110000) as u32).unwrap_or('�')),
            _ => source.push_str(rng.pick(&["\r\n", "\t", "\n", " ", "\"", "\\", "x", "0", "猫"])),
        }
    }
    source
}

fn token_soup(rng: &mut SplitMix64) -> String {
    const GROUPS: &[&[&str]] = &[
        &[
            "let", "var", "set", "to", "show", "function", "returns", "return",
        ],
        &[
            "if", "else", "while", "repeat", "times", "for", "each", "end",
        ],
        &[
            "true",
            "false",
            "not",
            "and",
            "or",
            "is",
            "is not",
            "is at least",
        ],
        &[
            "from",
            "in",
            "keep",
            "where",
            "transform",
            "take",
            "sort",
            "ascending",
        ],
        &[
            "dictionary",
            "empty",
            "lookup",
            "otherwise",
            "has key",
            "adding",
            "changing",
            "as",
        ],
        &[
            "removing", "first", "last", "item", "length", "of", "at", "position",
        ],
        &[
            "use",
            "Use",
            "use x from",
            "from \"x.ngbl\"",
            "from \"../x.ngbl\"",
            "from \"x.txt\"",
        ],
        &["record", "Record", "Student", "Student(", "x:", "of x"],
        &[
            "try",
            "Try",
            "try x(",
            "otherwise",
            "Otherwise",
            "otherwise fail",
            "as x",
        ],
        &[
            "fail",
            "Fail",
            "fail with",
            "fails",
            "or fails with",
            "with",
        ],
        &[
            "change",
            "change x",
            "change x:",
            "(change x,",
            "(x, change",
            "give",
            "give x",
            "give x:",
            "look x",
        ],
        &[
            "resource",
            "resource record",
            "Resource record Student:",
            "release",
            "release x",
            "Release x.",
            "= give x",
            "= look x",
        ],
        &[
            "read",
            "Read",
            "argument",
            "argument 1",
            "file",
            "from file",
        ],
        &[
            "Integer",
            "Text",
            "List",
            "Dictionary",
            "Boolean",
            "x",
            "\"猫\"",
            "\"unfinished",
        ],
        &[
            "Let", "be", "start at", "Show", "From", "Keep", "Add", "Save", "End",
        ],
        &["0", "1", "-1", "9223372036854775807", "9223372036854775808"],
        &[
            "-9223372036854775808",
            "-9223372036854775809",
            "quotient",
            "remainder",
        ],
        &[
            "=", "+", "-", "*", "<", ">", "<=", ">=", "==", "!=", "/", "%",
        ],
        &["(", ")", "[", "]", ",", ":", ".", "\n"],
    ];
    let mut source = rng
        .pick(&["", "show ", "show 1 ", "let x = ", "if ", "Show "])
        .to_owned();
    for _ in 0..1 + rng.index(48) {
        let group = GROUPS[rng.index(GROUPS.len())];
        source.push_str(rng.pick(group));
        source.push_str(rng.pick(&[" ", " ", " ", "", "\t", "\r\n"]));
    }
    source
}

fn tokens(line: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        match ch {
            ' ' | '\t' => continue,
            '"' => {
                while let Some((_, ch)) = chars.next() {
                    match ch {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '<' | '>' | '=' | '!' => {
                chars.next_if(|&(_, c)| c == '=');
            }
            '0'..='9' => while chars.next_if(|&(_, c)| c.is_ascii_digit()).is_some() {},
            'a'..='z' | 'A'..='Z' | '_' => {
                while chars
                    .next_if(|&(_, c)| c.is_ascii_alphanumeric() || c == '_')
                    .is_some()
                {}
            }
            _ => {}
        }
        let end = chars.peek().map_or(line.len(), |&(i, _)| i);
        result.push(&line[start..end]);
    }
    result
}

#[test]
fn token_edits_keep_text_and_operators_intact() {
    assert_eq!(
        tokens(r#"show f("a \"b\" 猫",x>=2)"#),
        [
            "show",
            "f",
            "(",
            r#""a \"b\" 猫""#,
            ",",
            "x",
            ">=",
            "2",
            ")"
        ]
    );
}

fn edit(parts: &mut Vec<&str>, operation: usize, rng: &mut SplitMix64) {
    let index = rng.index(parts.len());
    match operation {
        0 => {
            parts.remove(index);
        }
        2 if parts.len() > 1 => {
            let other = (index + 1 + rng.index(parts.len() - 1)) % parts.len();
            parts.swap(index, other);
        }
        1 | 2 => parts.insert(index, parts[index]),
        _ => unreachable!(),
    }
}

fn mutate(source: &str, round: usize, rng: &mut SplitMix64) -> String {
    let mut lines: Vec<_> = source.lines().collect();
    let replacement;
    match round % 8 {
        op @ 0..=2 => edit(&mut lines, op, rng),
        op @ 3..=5 => {
            let start = rng.index(lines.len());
            let index = (start..lines.len())
                .chain(0..start)
                .find(|&i| !lines[i].trim().is_empty())
                .expect("corpus program has a nonempty line");
            let mut parts = tokens(lines[index]);
            edit(&mut parts, op - 3, rng);
            replacement = parts.join(" ");
            lines[index] = &replacement;
        }
        6 => {
            let index = rng.index(lines.len());
            replacement = format!("{}{}", rng.pick(&["\t", " ", "      "]), lines[index]);
            lines[index] = &replacement;
        }
        _ => return source[..source.floor_char_boundary(rng.index(source.len()))].to_owned(),
    }
    lines.join("\n")
}

fn corpus() -> Vec<String> {
    let mut sources = Vec::new();
    for directory in ["examples", "examples/roster", "benches/workloads"] {
        let mut paths: Vec<_> = fs::read_dir(directory)
            .expect("source directory")
            .map(|entry| entry.expect("directory entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "ngbl"))
            .collect();
        assert!(!paths.is_empty(), "no programs in {directory}");
        paths.sort();
        for path in paths {
            let source = fs::read_to_string(&path).expect("UTF-8 Langible program");
            assert!(!source.trim().is_empty(), "empty program {path:?}");
            sources.push(source);
        }
    }
    sources
}

fn setting(name: &str, default: u64) -> u64 {
    match env::var(name) {
        Ok(value) => value
            .parse()
            .unwrap_or_else(|_| panic!("invalid {name}: {value:?}")),
        Err(env::VarError::NotPresent) => default,
        Err(error) => panic!("{name}: {error}"),
    }
}

fn check(source: &str, seed: u64, case: u64) -> bool {
    match catch_unwind(|| compile(source)) {
        Err(_) => panic!("compiler panic at seed {seed}, case {case}: {source:?}"),
        Ok(Ok(program)) => {
            assert!(
                !program.rust_source().is_empty(),
                "empty output at seed {seed}, case {case}: {source:?}"
            );
            true
        }
        Ok(Err(error)) => {
            let position = error.position();
            assert!(
                position.column > 0 && (1..=source.lines().count() + 1).contains(&position.line),
                "invalid diagnostic {error:?} at seed {seed}, case {case}: {source:?}"
            );
            false
        }
    }
}

fn message_without_position(error: Diagnostic) -> String {
    let message = error.to_string();
    let is_place = |word: &str| {
        word.trim_end_matches([',', ';'])
            .split_once(':')
            .is_some_and(|(line, column)| {
                [line, column]
                    .iter()
                    .all(|number| number.parse::<usize>().is_ok())
            })
    };
    message
        .split(' ')
        .filter(|word| !is_place(word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn check_format(source: &str, seed: u64, case: u64) {
    let context = format!("at seed {seed}, case {case}: {source:?}");
    let outcome = |source: &str| {
        compile(source)
            .map(|_| ())
            .map_err(message_without_position)
    };
    match catch_unwind(|| format_source(source)) {
        Err(_) => panic!("formatter panic {context}"),
        Ok(Err(FormatError::Internal)) => panic!("internal formatter error {context}"),
        Ok(Err(FormatError::Source(error))) => {
            assert_eq!(
                outcome(source),
                Err(message_without_position(error)),
                "{context}"
            );
        }
        Ok(Ok(formatted)) => {
            assert_eq!(outcome(&formatted), outcome(source), "{context}");
            assert_eq!(
                format_source(&formatted).expect("parse formatted source"),
                formatted,
                "{context}"
            );
        }
    }
}

#[test]
fn front_end_generates_rust_or_a_positioned_diagnostic() {
    let seed = setting("LANGIBLE_FUZZ_SEED", 42);
    let cases = setting("LANGIBLE_FUZZ_CASES", 3000);
    assert!(cases > 0, "LANGIBLE_FUZZ_CASES must be positive");
    let programs = corpus();
    let mut rng = SplitMix64(seed);
    let mut accepted = 0;
    thread::scope(|scope| {
        let (progress, receiver) = mpsc::channel();
        scope.spawn(move || {
            let mut current = 1;
            loop {
                match receiver.recv_timeout(Duration::from_secs(30)) {
                    Ok(case) => current = case,
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {
                        writeln!(io::stderr(), "fuzz timeout at seed {seed}, case {current}")
                            .expect("report timeout");
                        process::exit(1);
                    }
                }
            }
        });
        for i in 0..cases {
            progress.send(i + 1).expect("watchdog running");
            let source = match i % 3 {
                0 => characters(&mut rng),
                1 => token_soup(&mut rng),
                _ => {
                    let n = (i / 3) as usize;
                    let round = n / programs.len();
                    let mut source = mutate(&programs[n % programs.len()], round, &mut rng);
                    if round >= 8 && !source.trim().is_empty() && rng.index(2) == 0 {
                        source = mutate(&source, rng.index(8), &mut rng);
                    }
                    source
                }
            };
            check_format(&source, seed, i + 1);
            if check(&source, seed, i + 1) {
                accepted += 1;
            }
        }
    });
    println!(
        "seed {seed}, {cases} cases: {accepted} generated Rust, {} diagnostics",
        cases - accepted
    );
}
