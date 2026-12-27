# Functions and control flow

Status: implemented contract, 2026-12-14.

This contract extends the implemented [numbers and collections contract](numbers-and-collections.md).
It incorporates the creator's requested revisions to the initial function proposal.
The creator selected parameter/local-only value functions with required `returns`
and output outside functions. The rules below define this implementation slice.

## Type spelling and annotations

Use case-sensitive `Integer`, `Text`, `Boolean`, and `List of Integer` in source
annotations. Lowercase words in prose describe those types rather than providing
alternative source spellings. `List<Integer>` is not supported syntax. The
[text lists contract](text-lists.md) adds `List of Text`, and the [record contract](records.md) adds record names and
lists of records. Other list element types and nested lists remain outside this
slice.

Function parameters and value results require annotations. Local and top-level
bindings continue to infer their types; this slice does not add binding annotations.

```text
function passing_total(scores: List of Integer) returns Integer
    var total = 0
    for each score in scores
        if score >= 80
            set total to total + score
        end if
    end for
    return total
end function

show passing_total([72, 91, 84])
```

The output is `175` followed by LF. [`examples/functions.ngbl`](../../examples/functions.ngbl)
is a runnable variant.

## Block boundaries

Retain bare `end` and allow checked labels: `end function`, `end if`, `end while`,
`end for`, and `end from`. Examples in this contract use labels. Each closing line
closes exactly the innermost open block. A label must match that block; it cannot
skip intervening blocks. Report the closing position and identify the opening
position, for example, `this 'end for' closes an 'if' opened at 4:9`.

`end if` closes the whole conditional, including its `else` branch and any
[`else if` branches](#else-if-chains). `otherwise` is not a spelling of `else`; nested
conditionals remain available. The [recoverable errors contract](recoverable-errors.md)
uses it in `try` blocks and adds `end try`. Indentation formats source but does not create scope.

## `else if` chains

Status: implemented 2026-12-14.

```text
function grade(score: Integer) returns Text
    if score >= 90
        return "A"
    else if score >= 80
        return "B"
    else
        return "C"
    end if
end function
```

- One closing `end`, or `end if`, closes the whole `if ... else if ... else` chain.
  A mismatched label reports the position of the opening `if`.
- `else if` is written on one line. `else` followed by `if` on the next line is an
  `if` nested inside the `else` branch, which needs its own closing `end`.
- Conditions are evaluated top to bottom, each at most once, and only the first
  branch whose condition is true executes. Conditions after it are not evaluated, so
  they cannot produce runtime errors; they must still pass name and type checking.
  Every condition must be Boolean.
- The final `else` is optional and must come last. `else` or `else if` after a
  final `else` is rejected as an unexpected `else`. Each branch has its own scope.
- A chain establishes return coverage only when it ends with `else` and every
  branch returns.
- A chain is a sequence of sibling branches, not nested blocks: it consumes one
  level of the nesting budget regardless of length, and has no length limit.
- `otherwise`, `elif`, and multi-way `when`/`match` forms are out of scope.

## Collection expressions and statement loops

- `from ... end` produces a new integer list through expression-only stages.
  It cannot contain statement updates, output, or early returns. Calls from stages
  must obey the function-effect rules. Eager stage ordering, snapshots, and runtime
  error timing remain unchanged.
- `for each item in expression ... end for` executes statements once per integer
  occurrence, in input order, including duplicates. Evaluate the input once as a
  value snapshot before entering the loop. Later updates to its source binding do
  not change that iteration. Empty input executes no statements.
- `while condition ... end while` checks a Boolean condition before every iteration;
  an initially false condition executes no statements. There is no iteration limit.
  Recursion limits do not make loops terminate.
- `if condition ... else if condition ... else ... end if` executes only the
  selected branch. Every condition must be Boolean; integers, text, and lists are
  not implicitly true or false.

Loop bodies may contain `set` and, where the surrounding context permits them,
`show` and early `return`. A loop inside a function inherits that function's output
and mutation restrictions. `return` exits the enclosing function, not just its loop.
Top-level `return`, `break`, and `continue` are outside this slice.

An `add up` terminal collection stage would change a pipeline's result type and
requires its own contract, including empty input and checked-overflow behavior.
It is deliberately deferred from this contract.

## Scopes and values

Each function, branch, and loop body introduces a lexical scope. Body-local bindings
are recreated on each loop iteration. A name cannot shadow another visible name,
including parameters, loop items, and collection items. Sibling branches may reuse
a local name because their scopes do not overlap. Names do not escape their block.

Parameters and loop items behave as `let`: `set` cannot update them. A function can
declare local `var` bindings and update them from its nested blocks. Top-level
blocks can update an enclosing top-level `var`. Updates retain their inferred type.
The [ownership contract](ownership.md#look-and-change) adds one exception: a parameter
declared with `change` can be `set` and updated.

Arguments are evaluated left to right. Lists cross function boundaries as independent
value snapshots, matching existing owned-list behavior; no reference parameter or
element mutation is added. Returning a list preserves the same value semantics.
The [ownership contract](ownership.md#look-and-change) supersedes the exclusion of
reference parameters for arguments marked with `change`, which update the caller's
list, dictionary, or record. Unmarked arguments keep the rule above.

## Value functions

Functions are declared at top level. Inputs and outputs are limited to the four
existing types. Names have one signature; overloads, default arguments, nested
functions, closures, and generic functions are excluded. Signatures are available
for forward calls and mutual recursion, subject to any constant-capture rules.

A value function declares `returns Type` and uses explicit `return expression`.
Every reachable exit must return that type, or fail as the
[recoverable errors contract](recoverable-errors.md) describes. Returning without a value, returning
the wrong type, and falling through the function are check errors. A return inside
a loop alone does not establish coverage because the loop may execute zero times.
Both branches returning can establish coverage for a conditional with an `else`.

This slice prohibits reading or updating top-level `var` bindings. It also
prohibits `show` in value functions, including inside nested blocks or called
functions. This permits calls from collection stages without adding output or
external mutation. Checked failures still propagate and remain observable.
Calls with a [`change` argument](ownership.md#look-and-change) are not allowed in
collection stages, so this still holds for functions that change a parameter.

At most 128 Langible function calls may be active, including direct and
mutual recursion. Exceeding it reports a source-positioned runtime error at the
attempted call. Sequential calls release their depth on return. This is a prototype
policy requiring boundary tests, not a verified portable stack-safety guarantee.

## Boolean expressions

Add `true` and `false` literals and Boolean-only `not`, `and`, and `or` operators.
`and` and `or` evaluate their left operand first and evaluate the right operand only
when necessary. An unvisited right operand cannot produce a runtime error; it must
still pass name and type checking. `not` requires and returns Boolean.

Precedence, strongest to weakest:

1. Calls and parenthesized expressions.
2. Unary minus.
3. Multiplication, division, and remainder.
4. Addition and subtraction.
5. Existing integer comparisons.
6. `not`.
7. `and`.
8. `or`.

The [readability revisions](readability-revisions.md) reject forms whose meaning
depends on this table: `not` directly before a comparison must be written
`not (score >= 80)`, and mixing `and` with `or` requires parentheses. Comparisons still require integers; Boolean and text equality are deferred.
There is no implicit Boolean/integer conversion or new comparison chaining.

Reserve `true`, `false`, `not`, `and`, and `or` so their meaning cannot be changed by
binding names. This changes the milestone-two contract that allowed `true` and
`false` as names. Migration: rename affected
bindings. The existing contextual-word test must retain its `from`, `keep`, `take`,
and `where` coverage, while the `true` case moves to reserved-name rejection tests
and new literal tests. Other new words remain contextual where unambiguous.

## Sentence syntax

The [binary-search example](../../examples/binary-search.ngbl) uses the sentence
forms of functions, branches, loops, and updates. The grammar uses exact
capitalization and punctuation.

| Form | Meaning |
| --- | --- |
| `Let name be expression.` | Declare a fixed binding |
| `Let name start at expression.` | Declare a binding that can be updated |
| `Set name to expression.` | Update an existing changeable binding |
| `Function name(parameters) returns Type:` | Open a typed value function |
| `While condition:` | Open a loop |
| `If condition:`, `Else if condition:`, `Else:` | Open a branch |
| `End.` | Close the enclosing sentence block |
| `Return expression.` | Return a value from a function |
| `Show expression.` | Display a value outside a function |

Each block header and closing sentence occupies its own line. One `End.`
closes the entire `If` chain. The closing form follows the opener, including
when blocks of the two spellings are nested. The existing rules for scope,
return coverage, update permissions, and function effects apply.

`is equal to`, `is less than`, and `is at most` are integer comparisons
equivalent to `==`, `<`, and `<=`. The [plain wording contract](plain-wording.md)
replaces `==` with `is`, adds `is not`, `is not equal to`, `is greater than`,
`is at least`, and a `Repeat N times:` loop, and lets equality compare text and
Booleans. They have the same precedence, grouping,
and operand rules in either spelling of a statement. The words in these
phrases remain available as names.

## Selected dependencies and effects

### No top-level captures

Functions read only parameters and their local
bindings, and call other value functions. Pass configuration explicitly as an
argument. This keeps dependencies in the signature and avoids capture and
initialization-order rules in this milestone.

Top-level `let` capture is deferred. Before adding it, settle visibility, snapshot timing, calls
before a captured binding is initialized, and transitive captures through forward
or recursive calls before implementation. No capture policy is silently assumed.

### Functions without a result and output effects

Omitting `returns` is a check error in this slice. Functions with no value would need statement-call
syntax, rules for bare `return`, and a decision about `show` inside such functions.

Require `returns` on every function and defer
functions without a result. Keep output in top-level statements and their control
blocks. If output functions are included, distinguish them from value functions
and prevent calls to them from value functions and collection expressions,
including indirect calls.

## Nesting limits

Two separate limits, each of 128 levels, bound nesting. Exceeding either is a
source-positioned check error, never a compiler crash.

**Nesting budget.** Blocks and the nested parts of expressions share one budget.

- Each enclosing block uses one level, including a function body. A block header
  belongs to the level outside its block.
- A statement's expression starts at the level of its enclosing blocks. Each
  nested part starts one level deeper than the expression that holds it: a
  parenthesized expression, the right side of an operator, the operand of `-` or
  `not`, a call argument, a list item, a dictionary key or value, a part of a
  lookup, list read, or collection update, and a pipeline source or stage.
- An expression must start below level 128. A statement can therefore sit inside
  at most 127 blocks. A 128th nested block is accepted only when it is empty, and
  a 129th is rejected at its header.

**Expression depth.** This limit applies to each finished expression and does not
count enclosing blocks.

- A literal, a name, an empty collection, or a call without arguments has depth
  one. Every other expression is one level deeper than its deepest part. The depth
  can be at most 128.
- Parentheses add no depth here, but they do use the nesting budget.
- A chain such as `1 + 1 + 1` gains one level per operator, because each operator
  holds everything to its left. A sum of 128 literals is accepted and a sum of
  129 is rejected. The chain uses only one level of the nesting budget, because
  each right side starts one level below the whole expression.

For example, inside 120 nested blocks, a literal can have seven pairs of
parentheses but not eight, while a flat sum of 128 literals is still accepted.

Specification correction, 2026-12-27: this section first described a single
shared budget. The compiler has also applied the expression depth limit, separately
from blocks. The text now states both. The compiler's behavior is unchanged.

The CLI runs the compiler on a thread with a 16 MiB stack, sized from measured
needs at the limit; see the [compiler architecture](../architecture/compiler.md).

## Acceptance criteria

`tests/functions_control_flow.rs` encodes these criteria. Its tests were observed
failing against the numbers/list compiler before implementation.

- Parse the canonical type spellings; reject missing or unsupported annotations.
- Run the total example and test each supported parameter/result type.
- Check call arity, argument types, return types, forward calls, and name errors.
- Reject missing returns on a branch and a return confined to a possibly empty loop.
- Accept bare and matching labelled endings; reject mismatches at the closing token,
  including collection blocks nested inside control-flow blocks and vice versa.
- Execute only the selected conditional branch; test initially false and repeated
  while conditions, empty lists, duplicate items, ordered iteration, and source snapshots.
- Verify early return exits all surrounding blocks and ends the function.
- Reject scope leaks, visible-name shadowing, parameter/item updates, and global
  mutation from functions. Cover the selected constant-read and output policies.
- Preserve current native driver, checked arithmetic, list copying, stage error
  timing, contextual collection words, and unchanged text programs.
- Exercise Boolean precedence, short circuiting, skipped runtime errors, and static
  rejection of invalid skipped operands; reject newly reserved binding names.
- Test recursion at 128 active calls, failure at 129, mutual recursion, and depth
  release after sequential calls. Preserve readable errors without internal traces.
- Bound parser/block nesting as well as expression nesting and report malformed
  or excessive input through source diagnostics.

Passing these criteria would establish behavior on tested targets, not human
readability, termination, portable stack safety, or Rust-comparable performance.
