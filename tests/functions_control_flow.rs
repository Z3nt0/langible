use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use langible::compile;

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct SourceDirectory(PathBuf);

impl Drop for SourceDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the fixture directory can be cleaned");
    }
}

fn invoke(command: &str, source: &str, toolchain: bool) -> Output {
    let directory = SourceDirectory(std::env::temp_dir().join(format!(
        "langible-functions-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    )));
    fs::create_dir(&directory.0).expect("a fixture directory can be created");
    let path = directory.0.join("program.ngbl");
    fs::write(&path, source).expect("source can be written");
    let mut compiler = Command::new(env!("CARGO_BIN_EXE_langible"));
    compiler
        .arg(command)
        .arg(path)
        .env("RUST_BACKTRACE", "1")
        .env("LANGIBLE_NO_CACHE", "1");
    if !toolchain {
        compiler.env("PATH", "");
    }
    compiler.output().expect("the compiler can be started")
}

fn assert_output(source: &str, expected: &str) {
    let output = invoke("run", source, true);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected.as_bytes());
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_rejected(source: &str, expected: &str) {
    let error = match compile(source) {
        Ok(_) => panic!("invalid source was accepted: {source}"),
        Err(error) => error,
    };
    assert!(error.to_string().contains(expected), "{source}: {error}");
    assert!(error.position().line > 0);
    assert!(error.position().column > 0);
}

fn assert_runtime_error(source: &str, expected: &str) {
    assert!(
        compile(source).is_ok(),
        "valid typed source should pass check"
    );
    let output = invoke("run", source, true);
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains(expected), "{error}");
    assert!(error.contains("runtime error at "), "{error}");
    assert!(!error.contains("panicked"), "{error}");
    assert!(!error.contains("stack backtrace"), "{error}");
}

#[test]
fn sentence_comparisons_use_integer_precedence_and_preserve_names() {
    assert_output(
        concat!(
            "Let dictionary be 4.\nLet lookup be 1.\nLet is be 2.\nLet equal be 3.\n",
            "Show dictionary is equal to is + equal - 1.\n",
            "Show lookup is at most item at position 1 in [2].\n",
            "Show 2 * 3 is less than 7 and true.\n",
            "Show not (1 is equal to 2).\n",
        ),
        "true\ntrue\ntrue\ntrue\n",
    );
    assert_rejected("Show not 1 is equal to 2.", "needs parentheses");
    assert_rejected(
        "Show true is equal to 1.",
        "cannot compare boolean with integer",
    );
}

#[test]
fn sentence_blocks_require_their_header_and_closing_punctuation() {
    for (source, expected) in [
        ("While false\nEnd.", "expected ':'"),
        ("If true:\nElse\nEnd.", "expected ':'"),
        ("If true:\nElse if false\nEnd.", "expected ':'"),
        ("While false:\nEnd", "expected '.'"),
        ("Let total start at 1.\nSet total to 2", "expected '.'"),
        (
            "Function answer() returns Boolean:\n    Return true\nEnd.",
            "expected '.'",
        ),
        ("While false:\n", "expected 'End.'"),
        ("If true:\nend if", "unexpected 'end'"),
        ("if true\nEnd.", "unexpected 'End'"),
    ] {
        assert_rejected(source, expected);
    }
    assert_output(
        "If true:\n    if true\n        Show 1.\n    end if\nEnd.\n",
        "1\n",
    );
}

#[test]
fn sentence_statements_follow_binding_and_function_rules() {
    assert_output(
        "Let total start at 1.\nSet total to total + 2.\nShow total.",
        "3\n",
    );
    for (source, expected) in [
        (
            "Let total be 1.\nSet total to 2.",
            "cannot update immutable binding",
        ),
        ("Return true.", "return is only allowed inside a function"),
        (
            "Function answer() returns Boolean:\n    Show true.\n    Return true.\nEnd.",
            "show is not allowed inside a function",
        ),
        (
            "Function answer() returns Boolean:\n    If true:\n        Return true.\n    End.\nEnd.",
            "may finish without returning a value",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn totals_scores_with_a_typed_function_and_labelled_blocks() {
    assert_output(
        "function passing_total(scores: List of Integer) returns Integer\n var total = 0\n for each score in scores\n  if score >= 80\n   set total to total + score\n  end if\n end for\n return total\nend function\nshow passing_total([72, 91, 84])",
        "175\n",
    );
}

#[test]
fn supports_all_parameter_and_result_types_and_forward_calls() {
    assert_output(
        "show twice(3)\nfunction twice(n: Integer) returns Integer\n return add(n, n)\nend function\nfunction add(left: Integer, right: Integer) returns Integer\n return left + right\nend\nfunction message(text: Text, enabled: Boolean) returns Text\n if enabled\n  return text\n else\n  return \"disabled\"\n end if\nend function\nfunction flag() returns Boolean\n return true\nend function\nfunction values(items: List of Integer) returns List of Integer\n return items\nend function\nshow message(\"hello\", flag())\nshow message(\"hello\", false)\nshow flag()\nshow values([2, 2, 1])\nshow values([])",
        "6\nhello\ndisabled\ntrue\n[2, 2, 1]\n[]\n",
    );
}

#[test]
fn checks_functions_without_a_backend_or_execution() {
    let output = invoke(
        "check",
        "function fail() returns Integer\n return quotient(1, 0)\nend function\nshow fail()",
        false,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn uses_pure_calls_in_eager_collection_stages() {
    assert_output(
        "function qualifies(n: Integer) returns Boolean\n return n >= 80 and not (n > 95)\nend function\nfunction adjust(n: Integer) returns Integer\n return n + 5\nend function\nfunction adjusted(items: List of Integer) returns List of Integer\n return from score in items\n  keep where qualifies(score)\n  transform each adjust(score)\n end from\nend function\nshow adjusted([72, 91, 84, 99])",
        "[96, 89]\n",
    );
    assert_runtime_error(
        "function divide(n: Integer) returns Integer\n return quotient(10, n)\nend function\nshow from item in [0]\n transform each divide(item)\n take 0\nend from",
        "division by zero",
    );
}

#[test]
fn evaluates_boolean_operators_with_documented_precedence_and_short_circuiting() {
    assert_output(
        "show true\nshow false\nshow not false\nshow true or (false and false)\nshow (true or false) and false\nshow not (2 >= 3) and 1 + 2 is 3\nshow not not true\nshow false and quotient(1, 0) > 0\nshow true or quotient(1, 0) > 0\nvar enabled = true\nset enabled to false\nshow enabled\nshow from item in [0, 2]\n keep where item is not 0 and quotient(10, item) > 1\nend from",
        "true\nfalse\ntrue\ntrue\nfalse\ntrue\ntrue\nfalse\ntrue\nfalse\n[2]\n",
    );
    assert_runtime_error("show true and quotient(1, 0) > 0", "division by zero");
    assert_runtime_error("show false or quotient(1, 0) > 0", "division by zero");
}

#[test]
fn rejects_invalid_boolean_types_even_in_skipped_operands_and_reserves_words() {
    for (source, expected) in [
        ("show true and 1", "expected boolean"),
        ("show 1 or false", "expected boolean"),
        ("show not 1", "expected boolean"),
        ("show true or missing", "unknown name"),
        ("show false and \"text\"", "expected boolean"),
        ("show true is 1", "cannot compare boolean with integer"),
        ("var yes = true\nset yes to 1", "expected boolean"),
    ] {
        assert_rejected(source, expected);
    }
    for word in ["true", "false", "not", "and", "or"] {
        assert_rejected(&format!("let {word} = 1"), "reserved word");
        assert_rejected(
            &format!("function f({word}: Integer) returns Integer\n return 1\nend function"),
            "reserved word",
        );
    }
}

#[test]
fn branches_and_while_loops_observe_updates_and_skip_unselected_work() {
    assert_output(
        "var count = 0\nwhile count < 3\n let step = count + 1\n set count to step\n show count\nend while\nwhile false\n show quotient(1, 0)\nend while\nif count is 3\n show \"selected\"\nelse\n show quotient(1, 0)\nend if\nif false\n show quotient(1, 0)\nelse\n show \"other\"\nend if\nif true\n let local = 1\n show local\nelse\n let local = 2\n show local\nend if\nlet local = 3\nshow local",
        "1\n2\n3\nselected\nother\n1\n3\n",
    );
}

#[test]
fn iterates_a_snapshot_in_order_with_duplicates_and_nested_loops() {
    assert_output(
        "var items = [3, 1, 3]\nfor each item in items\n set items to [9]\n let current = item\n show current\nend for\nshow items\nfor each empty in []\n show quotient(1, 0)\nend for\nfor each outer in [1, 2]\n for each inner in [3, 4]\n  show outer * 10 + inner\n end for\nend for",
        "3\n1\n3\n[9]\n13\n14\n23\n24\n",
    );
}

#[test]
fn early_return_exits_nested_control_flow_and_skips_later_runtime_errors() {
    assert_output(
        "function first_positive(items: List of Integer) returns Integer\n for each item in items\n  if item > 0\n   while true\n    return item\n   end while\n  end if\n end for\n return 0\nend function\nfunction choose() returns Integer\n if true\n  return 4\n else\n  return quotient(1, 0)\n end if\nend function\nshow first_positive([-1, 7, 9])\nshow first_positive([])\nshow choose()",
        "7\n0\n4\n",
    );
}

#[test]
fn validates_returns_conservatively_and_checks_unreachable_source() {
    for (source, expected) in [
        (
            "function f() returns Integer\nend function",
            "may finish without returning",
        ),
        (
            "function f(n: Integer) returns Integer\n if n > 0\n  return n\n end if\nend function",
            "may finish without returning",
        ),
        (
            "function f() returns Integer\n for each n in [1]\n  return n\n end for\nend function",
            "may finish without returning",
        ),
        (
            "function f() returns Integer\n while true\n  return 1\n end while\nend function",
            "may finish without returning",
        ),
        (
            "function f() returns Integer\n return \"text\"\nend function",
            "expected integer",
        ),
        (
            "function f() returns Integer\n return\nend function",
            "expected a text literal or name",
        ),
        ("return 1", "return is only allowed inside a function"),
        (
            "function f() returns Integer\n return 1\n return missing\nend function",
            "unknown name",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_global_dependencies_output_and_nested_functions() {
    for (source, expected) in [
        (
            "let limit = 80\nfunction f() returns Integer\n return limit\nend function",
            "unknown name 'limit'",
        ),
        (
            "var limit = 80\nfunction f() returns Integer\n return limit\nend function",
            "unknown name 'limit'",
        ),
        (
            "var limit = 80\nfunction f() returns Integer\n set limit to 90\n return 1\nend function",
            "unknown name 'limit'",
        ),
        (
            "function f() returns Integer\n if true\n  show 1\n end if\n return 1\nend function",
            "show is not allowed inside a function",
        ),
        ("function f()\n show 1\nend function", "expected 'returns'"),
        (
            "function f() returns Integer\n function g() returns Integer\n  return 1\n end function\n return 1\nend function",
            "functions can only be declared at top level",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_scope_leaks_shadowing_and_updates_to_immutable_inputs() {
    for (source, expected) in [
        (
            "if true\n let hidden = 1\nend if\nshow hidden",
            "unknown name",
        ),
        (
            "for each item in [1]\n let hidden = item\nend for\nshow hidden",
            "unknown name",
        ),
        ("for each item in [1]\nend for\nshow item", "unknown name"),
        ("let n = 1\nif true\n let n = 2\nend if", "already declared"),
        (
            "for each n in [1]\n for each n in [2]\n end for\nend for",
            "already declared",
        ),
        (
            "function f(n: Integer) returns Integer\n var n = 2\n return n\nend function",
            "already declared",
        ),
        (
            "function f(n: Integer) returns Integer\n set n to 2\n return n\nend function",
            "cannot update immutable binding",
        ),
        (
            "for each n in [1]\n set n to 2\nend for",
            "cannot update immutable binding",
        ),
        (
            "function f(items: List of Integer) returns List of Integer\n set items to []\n return items\nend function",
            "cannot update immutable binding",
        ),
        ("if 1\nend if", "expected boolean"),
        ("while 1\nend while", "expected boolean"),
        ("for each n in 1\nend for", "expected integer list"),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_invalid_signatures_calls_and_function_name_collisions() {
    for (source, expected) in [
        (
            "function f(n) returns Integer\n return n\nend function",
            "expected ':'",
        ),
        (
            "function f(n: integer) returns Integer\n return n\nend function",
            "expected a type",
        ),
        (
            "function f(n: List<Integer>) returns Integer\n return 1\nend function",
            "expected 'of'",
        ),
        (
            "function f(n: List of Boolean) returns Integer\n return 1\nend function",
            "expected 'Integer' or 'Text'",
        ),
        (
            "function f(a: Integer, a: Integer) returns Integer\n return a\nend function",
            "already declared",
        ),
        (
            "function f() returns Integer\n return 1\nend function\nshow f(1)",
            "expects 0 arguments, found 1",
        ),
        (
            "function f(n: Integer) returns Integer\n return n\nend function\nshow f()",
            "expects 1 arguments, found 0",
        ),
        (
            "function f(n: Integer) returns Integer\n return n\nend function\nshow f(\"text\")",
            "expected integer",
        ),
        ("show missing()", "unknown function 'missing'"),
        ("let n = 1\nshow n()", "unknown function 'n'"),
        (
            "function f() returns Integer\n return 1\nend function\nfunction f() returns Integer\n return 2\nend function",
            "already declared",
        ),
        (
            "function f() returns Integer\n return 1\nend function\nlet f = 1",
            "already declared",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn accepts_bare_and_labelled_endings_and_nested_collection_blocks() {
    assert_output(
        "function f() returns List of Integer\n if true\n  return from n in from source in [3, 1, 2]\n   sort ascending\n  end from\n   take 2\n  end from\n else\n  return []\n end\nend function\nfor each item in f()\n if item > 0\n  show item\n end\nend",
        "1\n2\n",
    );
    assert_output(
        "let function = 1\nlet if = 2\nlet Integer = 3\nshow function + if + Integer",
        "6\n",
    );
}

#[test]
fn reports_mislabelled_endings_at_the_closing_position() {
    let source =
        "function f() returns Integer\n if true\n  return 1\n end for\n return 0\nend function";
    let error = compile(source)
        .err()
        .expect("a mismatched ending must fail");
    assert_eq!((error.position().line, error.position().column), (4, 2));
    assert!(
        error
            .to_string()
            .contains("this 'end for' closes an 'if' opened at 2:2"),
        "{error}"
    );
    for (source, expected) in [
        ("show from n in [1]\nend if", "closes a 'from'"),
        ("if true\nend function", "closes an 'if'"),
        ("while false\nend for", "closes a 'while'"),
        ("for each n in []\nend while", "closes a 'for'"),
        (
            "function f() returns Integer\n return 1\nend from",
            "closes a 'function'",
        ),
        ("if true\n show 1", "expected 'end' to close 'if'"),
        ("if true\nelse\nelse\nend if", "unexpected 'else'"),
        ("else", "unexpected 'else'"),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn copies_lists_across_calls_and_keeps_local_updates_private() {
    assert_output(
        "function changed(items: List of Integer) returns List of Integer\n var local = items\n set local to from n in local\n  transform each n + 1\n end from\n return local\nend function\nvar original = [1, 2]\nlet adjusted = changed(original)\nset original to [9]\nshow adjusted\nshow original\nshow changed([])",
        "[2, 3]\n[9]\n[]\n",
    );
}

#[test]
fn evaluates_call_arguments_left_to_right_and_reports_function_source_errors() {
    assert_runtime_error(
        "function add(a: Integer, b: Integer) returns Integer\n return a + b\nend function\nshow add(quotient(1, 0), 9223372036854775807 + 1)",
        "runtime error at 4:10: division by zero",
    );
    assert_runtime_error(
        "function fail() returns Integer\n return quotient(1, 0)\nend function\nshow fail()",
        "runtime error at 2:9: division by zero",
    );
}

#[test]
fn supports_direct_and_mutual_recursion_and_releases_depth_after_returns() {
    assert_output(
        "function countdown(n: Integer) returns Integer\n if n is 0\n  return 0\n else\n  return countdown(n - 1)\n end if\nend function\nshow countdown(127)\nshow countdown(127)\nfunction even(n: Integer) returns Boolean\n if n is 0\n  return true\n else\n  return odd(n - 1)\n end if\nend function\nfunction odd(n: Integer) returns Boolean\n if n is 0\n  return false\n else\n  return even(n - 1)\n end if\nend function\nshow even(12)\nshow odd(12)",
        "0\n0\ntrue\nfalse\n",
    );
    assert_runtime_error(
        "function countdown(n: Integer) returns Integer\n if n is 0\n  return 0\n end if\n return countdown(n - 1)\nend function\nshow countdown(128)",
        "runtime error at 5:9: function call depth exceeds 128",
    );
    assert_runtime_error(
        "function first() returns Integer\n return second()\nend function\nfunction second() returns Integer\n return first()\nend function\nshow first()",
        "function call depth exceeds 128",
    );
}

#[test]
fn rejects_excessive_block_call_and_boolean_nesting() {
    let blocks = format!(
        "{}show 1\n{}",
        "if true\n".repeat(140),
        "end if\n".repeat(140)
    );
    assert_rejected(&blocks, "nesting");
    let calls = format!(
        "function f(n: Integer) returns Integer\n return n\nend function\nshow {}1{}",
        "f(".repeat(140),
        ")".repeat(140)
    );
    assert_rejected(&calls, "nesting");
    assert_rejected(&format!("show {}true", "not ".repeat(140)), "nesting");
}

#[test]
fn checks_programs_at_the_maximum_nesting_depth_through_the_cli() {
    for source in [
        format!(
            "{}show 1\n{}",
            "if true\n".repeat(127),
            "end if\n".repeat(127)
        ),
        format!("show {}true", "not ".repeat(127)),
        format!(
            "function f(n: Integer) returns Integer\n return n\nend function\nshow {}1{}",
            "f(".repeat(127),
            ")".repeat(127)
        ),
        format!("show {}1{}", "(".repeat(127), ")".repeat(127)),
    ] {
        let output = invoke("check", &source, false);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn selects_the_first_true_branch_of_an_else_if_chain() {
    assert_output(
        "function grade(score: Integer) returns Text\n if score >= 90\n  return \"A\"\n else if score >= 80\n  return \"B\"\n else if score >= 70\n  return \"C\"\n else\n  return \"F\"\n end if\nend function\nshow grade(95)\nshow grade(85)\nshow grade(75)\nshow grade(10)\nfor each n in [1, 2, 3]\n if n is 1\n  show \"one\"\n else if n is 2\n  show \"two\"\n end\nend for",
        "A\nB\nC\nF\none\ntwo\n",
    );
}

#[test]
fn evaluates_else_if_conditions_in_order_and_skips_later_ones() {
    assert_output(
        "if false\n show 1\nelse if true\n show \"second\"\nelse if quotient(1, 0) > 0\n show 3\nelse\n show quotient(1, 0)\nend if\nif 1 > 2\n show 1\nelse if 2 > 3\n show 2\nend if\nshow \"done\"",
        "second\ndone\n",
    );
    assert_runtime_error(
        "if false\n show 1\nelse if quotient(1, 0) > 0\n show 2\nend if",
        "runtime error at 3:9: division by zero",
    );
}

#[test]
fn gives_each_else_if_branch_its_own_scope() {
    assert_output(
        "if false\n let local = 1\n show local\nelse if true\n let local = 2\n show local\nelse\n let local = 3\n show local\nend if\nlet local = 4\nshow local",
        "2\n4\n",
    );
    for (source, expected) in [
        (
            "if false\nelse if true\n let hidden = 1\nend if\nshow hidden",
            "unknown name",
        ),
        (
            "let n = 1\nif false\nelse if true\n let n = 2\nend if",
            "already declared",
        ),
        ("if false\nelse if 1\nend if", "expected boolean"),
        ("if true\nelse if missing\nend if", "unknown name"),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn requires_a_final_else_for_else_if_return_coverage() {
    for (source, expected) in [
        (
            "function f(n: Integer) returns Integer\n if n > 0\n  return 1\n else if n < 0\n  return 2\n end if\nend function",
            "may finish without returning",
        ),
        (
            "function f(n: Integer) returns Integer\n if n > 0\n  return 1\n else if n < 0\n  let x = 2\n else\n  return 3\n end if\nend function",
            "may finish without returning",
        ),
    ] {
        assert_rejected(source, expected);
    }
}

#[test]
fn rejects_malformed_else_if_chains_and_mislabelled_endings() {
    let error = compile("if true\n show 1\nelse if false\n show 2\nend while")
        .err()
        .expect("a mismatched ending must fail");
    assert_eq!((error.position().line, error.position().column), (5, 1));
    assert!(
        error
            .to_string()
            .contains("this 'end while' closes an 'if' opened at 1:1"),
        "{error}"
    );
    for (source, expected) in [
        ("if true\nelse\nelse if false\nend if", "unexpected 'else'"),
        (
            "if true\nelse if\nend if",
            "expected a text literal or name",
        ),
        (
            "if true\nelse if false show 1\nend if",
            "expected a newline",
        ),
        (
            "if true\nelse if false\n show 1",
            "expected 'end' to close 'if'",
        ),
        ("else if true\nend if", "unexpected 'else'"),
        (
            "if true\nelse\n if false\n  show 1\nend if",
            "expected 'end' to close 'if'",
        ),
    ] {
        assert_rejected(source, expected);
    }
    assert_output("if false\nelse\n if true\n  show 1\n end if\nend if", "1\n");
}

#[test]
fn long_else_if_chains_do_not_consume_the_nesting_budget() {
    let branches: String = (1..=300)
        .map(|value| format!("else if n is {value}\n show {value}\n"))
        .collect();
    let chain = format!("let n = 300\nif n is 0\n show 0\n{branches}end if");
    assert_output(&chain, "300\n");
    let nested = format!(
        "{}if false\n{}else\n show 1\nend if\n{}",
        "if true\n".repeat(126),
        "else if false\n".repeat(200),
        "end if\n".repeat(126)
    );
    let output = invoke("check", &nested, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn runs_the_functions_example_verbatim() {
    assert_output(
        include_str!("../examples/functions.ngbl"),
        "175\n[91]\nC\nA\nB\n3\n2\n1\n",
    );
}
