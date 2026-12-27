use super::ir::{Body, LocalId, OperationKind, Terminator};
use super::lower::lower;
use crate::validate::{Type, ValidatedProgram};
use crate::{lexer, parser, validate};

fn validated(source: &str) -> ValidatedProgram {
    let tokens = lexer::lex(source).expect("lex the program");
    let program = parser::parse(tokens).expect("parse the program");
    validate::validate(program).unwrap_or_else(|error| panic!("{error}: {source}"))
}

fn rendered(program: &ValidatedProgram, body: &Body) -> String {
    let name = |LocalId(local): &LocalId| {
        let declared = &program.names[body.locals[*local].binding.0];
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
                    OperationKind::Check => String::from("check"),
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
    rendered(&program, &lower(&program.names, &[], &program.statements))
}

fn function(source: &str) -> String {
    let program = validated(source);
    let function = &program.functions[0];
    rendered(
        &program,
        &lower(&program.names, &function.parameters, &function.body),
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
