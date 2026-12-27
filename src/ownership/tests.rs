use std::fs;
use std::process::Command;

use super::Declared;
use super::ir::{Body, LocalId, OpenId, OperationKind, Role, Terminator};
use super::lower::lower;
use crate::validate::{Type, ValidatedProgram};
use crate::{codegen, lexer, parser, validate};

fn validated(source: &str) -> ValidatedProgram {
    let tokens = lexer::lex(source).expect("lex the program");
    let program = parser::parse(tokens).expect("parse the program");
    validate::validate(program).unwrap_or_else(|error| panic!("{error}: {source}"))
}

fn declared(program: &ValidatedProgram) -> Declared<'_> {
    Declared {
        names: &program.names,
        records: &program.records,
    }
}

fn rendered(program: &ValidatedProgram, body: &Body) -> String {
    let name = |LocalId(local): &LocalId| {
        let Some(binding) = body.locals[*local].binding else {
            return String::from("unnamed");
        };
        let declared = &program.names[binding.0];
        let kind = match declared.kind {
            Type::Integer => "Integer",
            Type::Text => "Text",
            Type::Boolean => "Boolean",
            Type::List(_) => "List",
            Type::Dictionary(..) => "Dictionary",
            Type::Record(_) => "Record",
        };
        format!("{}: {kind}", declared.text)
    };
    let mut lines = Vec::new();
    for (index, block) in body.blocks.iter().enumerate() {
        let mut parts: Vec<_> = block
            .operations
            .iter()
            .map(|operation| {
                let step = match &operation.kind {
                    OperationKind::Declare(local) => format!("declare {}", name(local)),
                    OperationKind::Read(local) => format!("read {}", name(local)),
                    OperationKind::Change(local) => format!("change {}", name(local)),
                    OperationKind::Assign(local) => format!("assign {}", name(local)),
                    OperationKind::Make(local) => format!("make {}", name(local)),
                    OperationKind::Move { from, to } => {
                        format!("move {} to {}", name(from), name(to))
                    }
                    OperationKind::HandOver(local) => format!("hand over {}", name(local)),
                    OperationKind::Release(local, _) => format!("release {}", name(local)),
                    OperationKind::Check(_) => String::from("check"),
                };
                let position = operation.position;
                format!("{step} at {}:{}", position.line, position.column)
            })
            .collect();
        parts.push(match &block.terminator {
            Terminator::Jump(target) => format!("jump {}", target.0),
            Terminator::Branch(first, second) => format!("branch {} {}", first.0, second.0),
            Terminator::Return => String::from("return"),
            Terminator::Fail => String::from("fail"),
        });
        lines.push(format!("{index}: {}", parts.join("; ")));
    }
    lines.join("\n")
}

fn statements(source: &str) -> String {
    let program = validated(source);
    rendered(
        &program,
        &lower(declared(&program), &[], &program.statements),
    )
}

fn function(source: &str) -> String {
    let program = validated(source);
    let function = &program.functions[0];
    rendered(
        &program,
        &lower(declared(&program), &function.parameters, &function.body),
    )
}

#[test]
fn straight_code_keeps_evaluation_order_and_positions() {
    assert_eq!(
        statements("var total = 1\nset total to total + quotient(total, 2)\nshow total\n"),
        "0: declare total: Integer at 1:5; read total: Integer at 2:14; read total: Integer at 2:31; check at 2:22; check at 2:20; assign total: Integer at 2:5; read total: Integer at 3:6; check at 3:6; return"
    );
}

#[test]
fn a_changed_argument_is_lent_before_the_call_that_can_fail() {
    assert_eq!(
        function(
            "function twice(change names: List of Text, name: Text) returns Integer\n    return twice(change names, name)\nend function\n"
        ),
        "0: declare names: List at 1:23; declare name: Text at 1:44; change names: List at 2:25; read name: Text at 2:32; check at 2:12; return\n1: return"
    );
}

#[test]
fn branches_split_and_join() {
    assert_eq!(
        statements(
            "let n = 1\nif n > 1\n    show 1\nelse if n > 0\n    show 2\nelse\n    show 3\nend if\nshow 4\n"
        ),
        "0: declare n: Integer at 1:5; read n: Integer at 2:4; branch 1 2\n1: check at 3:10; jump 5\n2: read n: Integer at 4:9; branch 3 4\n3: check at 5:10; jump 5\n4: check at 7:10; jump 5\n5: check at 9:6; return"
    );
}

#[test]
fn an_if_without_else_can_skip_its_body() {
    assert_eq!(
        statements("if true\n    show 1\nend if\n"),
        "0: branch 1 2\n1: check at 2:10; jump 3\n2: jump 3\n3: return"
    );
}

#[test]
fn a_returning_branch_does_not_reach_the_code_after_it() {
    assert_eq!(
        function(
            "function f(n: Integer) returns Integer\n    if n > 0\n        return n\n    end if\n    return 0\nend function\n"
        ),
        "0: declare n: Integer at 1:12; read n: Integer at 2:8; branch 1 2\n1: read n: Integer at 3:16; return\n2: jump 4\n3: jump 4\n4: return\n5: return"
    );
}

#[test]
fn loops_return_to_the_block_that_decides_the_next_round() {
    assert_eq!(
        statements("var n = 2\nwhile n > 0\n    set n to n - 1\nend while\n"),
        "0: declare n: Integer at 1:5; jump 1\n1: read n: Integer at 2:7; branch 2 3\n2: read n: Integer at 3:14; check at 3:16; assign n: Integer at 3:9; jump 1\n3: return"
    );
    assert_eq!(
        statements("repeat 2 times\n    show 1\nend repeat\n"),
        "0: check at 1:8; jump 1\n1: branch 2 3\n2: check at 2:10; jump 1\n3: return"
    );
    assert_eq!(
        statements("for each n in [1, 2]\n    show n\nend for\n"),
        "0: jump 1\n1: branch 2 3\n2: declare n: Integer at 1:10; read n: Integer at 2:10; check at 2:10; jump 1\n3: return"
    );
}

#[test]
fn skipped_operands_and_fallbacks_are_branches() {
    assert_eq!(
        statements("let a = true\nshow a and a\n"),
        "0: declare a: Boolean at 1:5; read a: Boolean at 2:6; branch 1 2\n1: read a: Boolean at 2:12; jump 2\n2: check at 2:8; return"
    );
    assert_eq!(
        statements("let d = dictionary 1 to 2 end\nlet n = 3\nshow lookup n in d otherwise n\n"),
        "0: check at 1:20; declare d: Dictionary at 1:5; declare n: Integer at 2:5; read n: Integer at 3:13; read d: Dictionary at 3:18; branch 1 2\n1: read n: Integer at 3:30; jump 2\n2: check at 3:6; return"
    );
}

const CHECKED: &str = "record Low\n    score: Integer\nend record\nfunction f(n: Integer) returns Integer or fails with Low\n    fail with Low(score: n)\nend function\n";

#[test]
fn failures_leave_through_their_own_edge() {
    assert_eq!(
        function(CHECKED),
        "0: declare n: Integer at 4:12; read n: Integer at 5:26; fail\n1: return"
    );
    assert_eq!(
        statements(&format!("{CHECKED}show try f(1) otherwise 2\n")),
        "0: check at 7:10; branch 1 2\n1: jump 3\n2: jump 3\n3: check at 7:6; return"
    );
    assert_eq!(
        statements(&format!("{CHECKED}show try f(1) otherwise fail\n")),
        "0: check at 7:10; branch 1 2\n1: jump 3\n2: fail\n3: check at 7:6; return"
    );
    assert_eq!(
        statements(&format!(
            "{CHECKED}try f(1) as n\n    show n\notherwise as low\n    show low\nend try\n"
        )),
        "0: check at 7:5; branch 1 2\n1: declare n: Integer at 7:13; read n: Integer at 8:10; check at 8:10; jump 3\n2: declare low: Record at 9:14; read low: Record at 10:10; check at 10:10; jump 3\n3: return"
    );
}

#[test]
fn collection_stages_run_their_expression_in_a_loop() {
    assert_eq!(
        statements(
            "show from n in [1]\n    keep where n > 0\n    take 2\n    sort ascending\nend\n"
        ),
        "0: jump 1\n1: branch 2 3\n2: declare n: Integer at 1:11; read n: Integer at 2:16; jump 1\n3: check at 3:5; check at 1:6; return"
    );
}

struct Trace {
    function: Option<usize>,
    choices: &'static [bool],
    calls: &'static [((usize, usize), Trace)],
    stops_at: Option<(usize, usize)>,
}

const STRAIGHT: Trace = Trace {
    function: None,
    choices: &[],
    calls: &[],
    stops_at: None,
};

struct Walk<'a> {
    program: &'a ValidatedProgram,
    body: &'a Body,
    held: Vec<Option<String>>,
    handed_over: Vec<String>,
    released: Vec<String>,
}

impl Walk<'_> {
    fn name(&self, LocalId(local): LocalId) -> Option<String> {
        self.body.locals[local]
            .binding
            .map(|id| self.program.names[id.0].text.clone())
    }

    fn follow(&mut self, operation: &OperationKind) {
        match *operation {
            OperationKind::Declare(local) => {
                if self.body.locals[local.0].role == Role::Owner {
                    self.held[local.0] = self.name(local);
                }
            }
            OperationKind::Make(LocalId(local)) => {
                assert!(self.held[local].is_none(), "nothing is overwritten");
                self.held[local] = Some(String::from("unnamed"));
            }
            OperationKind::Move { from, to } => {
                let value = self.held[from.0].take().expect("a held value moves");
                assert!(self.held[to.0].is_none(), "nothing is overwritten");
                self.held[to.0] = match self.name(to) {
                    Some(name) if value == "unnamed" => Some(name),
                    _ => Some(value),
                };
            }
            OperationKind::HandOver(LocalId(local)) => {
                self.handed_over.extend(self.held[local].take());
            }
            OperationKind::Release(LocalId(local), _) => {
                self.released.extend(self.held[local].take());
            }
            OperationKind::Read(_)
            | OperationKind::Change(_)
            | OperationKind::Assign(_)
            | OperationKind::Check(_) => {}
        }
    }

    fn unwind(&mut self, mut open: Option<OpenId>) {
        while let Some(OpenId(resource)) = open {
            let resource = &self.body.open[resource];
            self.released.extend(self.held[resource.local.0].take());
            open = resource.outer;
        }
    }
}

fn walked(program: &ValidatedProgram, trace: &Trace) -> Vec<String> {
    let body = match trace.function {
        Some(index) => {
            let function = &program.functions[index];
            lower(declared(program), &function.parameters, &function.body)
        }
        None => lower(declared(program), &[], &program.statements),
    };
    let mut walk = Walk {
        program,
        body: &body,
        held: vec![None; body.locals.len()],
        handed_over: Vec::new(),
        released: Vec::new(),
    };
    let mut choices = trace.choices.iter();
    let mut block = 0;
    loop {
        for operation in &body.blocks[block].operations {
            walk.follow(&operation.kind);
            let OperationKind::Check(open) = operation.kind else {
                continue;
            };
            let place = (operation.position.line, operation.position.column);
            let handed_over = std::mem::take(&mut walk.handed_over);
            match trace.calls.iter().find(|(call, _)| *call == place) {
                Some((_, call)) => walk.released.extend(walked(program, call)),
                None => walk.released.extend(handed_over),
            }
            if trace.stops_at == Some(place) {
                walk.unwind(open);
                assert!(walk.held.iter().all(Option::is_none), "all are released");
                return walk.released;
            }
        }
        block = match body.blocks[block].terminator {
            Terminator::Jump(next) => next.0,
            Terminator::Branch(first, second) => {
                if *choices.next().expect("a choice for every branch") {
                    first.0
                } else {
                    second.0
                }
            }
            Terminator::Return | Terminator::Fail => break,
        };
    }
    assert!(choices.next().is_none(), "every choice is used");
    assert!(trace.stops_at.is_none(), "the walk reaches the stop");
    let results = walk.held.iter().flatten().count();
    assert!(results <= 1, "only a result leaves");
    walk.released
}

fn natively_released(name: &str, program: &ValidatedProgram) -> Vec<String> {
    let directory =
        std::env::temp_dir().join(format!("langible-release-{}-{name}", std::process::id()));
    fs::create_dir(&directory).expect("create test directory");
    let source = directory.join("program.rs");
    let executable = directory.join("program.exe");
    let reporting = "impl Drop for _NgblRecord0 {\nfn drop(&mut self) { eprintln!(\"released {}\", self._field_0); }\n}\n";
    fs::write(&source, codegen::generate(program) + reporting).expect("write Rust source");
    let compiled = Command::new("rustc")
        .args(["--edition=2024", "-Awarnings", "-o"])
        .args([&executable, &source])
        .output()
        .expect("start rustc");
    let output = Command::new(&executable).output();
    fs::remove_dir_all(&directory).expect("remove test directory");
    assert!(
        compiled.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    String::from_utf8(output.expect("start the program").stderr)
        .expect("read the releases")
        .lines()
        .filter_map(|line| line.strip_prefix("released "))
        .map(str::to_owned)
        .collect()
}

const RELEASE_PROGRAM: &str = r#"resource record Ticket
    owner: Text
end record
function label(ticket: Ticket) returns Text
    return owner of ticket
end function
function redeem(give ticket: Ticket) returns Text
    return owner of ticket
end function
function renew(give ticket: Ticket, name: Text) returns Ticket
    return Ticket(owner: name)
end function
function both(give ticket: Ticket, number: Integer) returns Text
    return label(ticket)
end function
"#;

fn releases(name: &str, statements: &str, trace: &Trace, expected: &[&str]) {
    let program = validated(&format!("{RELEASE_PROGRAM}{statements}"));
    assert_eq!(walked(&program, trace), expected, "{name}");
    assert_eq!(natively_released(name, &program), expected, "{name}");
}

#[test]
fn resources_in_one_block_are_released_in_reverse_order() {
    releases(
        "one-block",
        "let a = Ticket(owner: \"a\")\nlet b = Ticket(owner: \"b\")\nshow label(a)\n",
        &STRAIGHT,
        &["b", "a"],
    );
}

#[test]
fn a_nested_return_releases_everything_except_the_result() {
    releases(
        "nested-return",
        r#"function f(give p: Ticket, give q: Ticket) returns Ticket
    let a = Ticket(owner: "a")
    if true
        let b = Ticket(owner: "b")
        let c = Ticket(owner: "c")
        return b
    end if
    return a
end function
let b = f(Ticket(owner: "p"), Ticket(owner: "q"))
"#,
        &Trace {
            calls: &[(
                (25, 9),
                Trace {
                    function: Some(4),
                    choices: &[true],
                    ..STRAIGHT
                },
            )],
            ..STRAIGHT
        },
        &["c", "a", "q", "p", "b"],
    );
}

#[test]
fn a_loop_body_releases_its_resources_every_round() {
    releases(
        "every-round",
        r#"repeat 2 times
    let a = Ticket(owner: "a")
    let b = Ticket(owner: "b")
end repeat
let c = Ticket(owner: "c")
"#,
        &Trace {
            choices: &[true, true, false],
            ..STRAIGHT
        },
        &["b", "a", "b", "a", "c"],
    );
}

#[test]
fn a_resource_given_on_one_path_is_released_at_the_end_of_the_others() {
    for (name, choice, expected) in [
        ("given-path", "true", &["a", "b"]),
        ("kept-path", "false", &["b", "a"]),
    ] {
        releases(
            name,
            &format!(
                "let a = Ticket(owner: \"a\")\nlet b = Ticket(owner: \"b\")\nif {choice}\n    let used = redeem(give a)\nend if\n"
            ),
            &Trace {
                choices: if choice == "true" { &[true] } else { &[false] },
                ..STRAIGHT
            },
            expected,
        );
    }
}

#[test]
fn release_happens_at_its_line_and_not_again() {
    releases(
        "asked",
        "let a = Ticket(owner: \"a\")\nlet b = Ticket(owner: \"b\")\nrelease a\nlet c = Ticket(owner: \"c\")\n",
        &STRAIGHT,
        &["a", "c", "b"],
    );
}

#[test]
fn set_releases_the_old_value_after_the_new_one_is_ready() {
    releases(
        "replaced",
        r#"var a = Ticket(owner: "a")
var b = Ticket(owner: "b")
set a to renew(give b, "a")
set b to Ticket(owner: "b")
let c = give a
"#,
        &STRAIGHT,
        &["b", "a", "a", "b"],
    );
}

#[test]
fn a_resource_without_a_name_is_released_with_its_expression() {
    releases(
        "unnamed",
        r#"let a = Ticket(owner: "a")
let first = [label(Ticket(owner: "unnamed")), redeem(give a)]
if label(Ticket(owner: "unnamed")) is "x" or label(Ticket(owner: "unnamed")) is "y"
    show 1
end if
let b = Ticket(owner: "b")
show Ticket(owner: "unnamed")
"#,
        &Trace {
            choices: &[true, false],
            ..STRAIGHT
        },
        &["a", "unnamed", "unnamed", "unnamed", "unnamed", "b"],
    );
    releases(
        "own-end",
        r#"let a = Ticket(owner: "a")
let b = Ticket(owner: "b")
var c = Ticket(owner: "c")
let names = dictionary 1 to label(Ticket(owner: "unnamed")), 2 to redeem(give a) end
let numbers = from n in [length of [label(Ticket(owner: "unnamed"))]]
    keep where label(Ticket(owner: "unnamed")) is "unnamed"
end
let texts = [lookup 3 in names otherwise label(Ticket(owner: "unnamed")), redeem(give b)]
let more = (names adding 3 as label(Ticket(owner: "unnamed"))) adding 4 as redeem(give c)
"#,
        &Trace {
            choices: &[true, false, true],
            ..STRAIGHT
        },
        &[
            "unnamed", "a", "unnamed", "unnamed", "unnamed", "b", "unnamed", "c",
        ],
    );
}

#[test]
fn an_error_in_an_argument_releases_what_the_call_was_given_first() {
    releases(
        "argument-error",
        r#"let a = Ticket(owner: "a")
let b = Ticket(owner: "b")
let text = both(give a, quotient(1, 0))
"#,
        &Trace {
            stops_at: Some((18, 25)),
            ..STRAIGHT
        },
        &["a", "b"],
    );
}

#[test]
fn a_runtime_error_releases_the_innermost_resources_first() {
    releases(
        "two-calls-deep",
        r#"function inner(give d: Ticket) returns Integer
    let a = Ticket(owner: "a")
    repeat 1 times
        let b = Ticket(owner: "b")
        return quotient(1, 0)
    end repeat
    return 1
end function
function outer(ticket: Ticket) returns Integer
    let c = Ticket(owner: "c")
    let d = Ticket(owner: "d")
    return inner(give d)
end function
let e = Ticket(owner: "e")
show outer(e)
"#,
        &Trace {
            calls: &[(
                (30, 6),
                Trace {
                    function: Some(5),
                    calls: &[(
                        (27, 12),
                        Trace {
                            function: Some(4),
                            choices: &[true],
                            stops_at: Some((20, 16)),
                            ..STRAIGHT
                        },
                    )],
                    stops_at: Some((27, 12)),
                    ..STRAIGHT
                },
            )],
            stops_at: Some((30, 6)),
            ..STRAIGHT
        },
        &["b", "a", "d", "c", "e"],
    );
}

const BOARDING: &str = r#"record Late
    day: Integer
end record
function board(give p: Ticket, day: Integer) returns Ticket or fails with Late
    let a = Ticket(owner: "a")
    if day > 1
        fail with Late(day: day)
    end if
    return a
end function
function pass(day: Integer) returns Ticket or fails with Late
    let b = Ticket(owner: "b")
    return try board(Ticket(owner: "p"), day) otherwise fail
end function
"#;

#[test]
fn a_failure_releases_like_a_return() {
    releases(
        "failure",
        &format!(
            "{BOARDING}try pass(2) as a\n    show label(a)\notherwise\n    let c = Ticket(owner: \"c\")\n    show 1\nend try\n"
        ),
        &Trace {
            choices: &[false],
            calls: &[(
                (30, 5),
                Trace {
                    function: Some(5),
                    choices: &[false],
                    calls: &[(
                        (28, 16),
                        Trace {
                            function: Some(4),
                            choices: &[true],
                            ..STRAIGHT
                        },
                    )],
                    ..STRAIGHT
                },
            )],
            ..STRAIGHT
        },
        &["a", "p", "b", "c"],
    );
    releases(
        "no-failure",
        &format!(
            "{BOARDING}try pass(1) as a\n    let c = Ticket(owner: \"c\")\n    show label(a)\notherwise\n    show 1\nend try\n"
        ),
        &Trace {
            choices: &[true],
            calls: &[(
                (30, 5),
                Trace {
                    function: Some(5),
                    choices: &[true],
                    calls: &[(
                        (28, 16),
                        Trace {
                            function: Some(4),
                            choices: &[false],
                            ..STRAIGHT
                        },
                    )],
                    ..STRAIGHT
                },
            )],
            ..STRAIGHT
        },
        &["p", "b", "c", "a"],
    );
}
