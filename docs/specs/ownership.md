# Ownership and resource lifetimes

Status: implemented language contract, 2026-12-27. The creator approved the
recommended option of each decision, D1 to D10, before implementation.
`tests/ownership.rs` encodes the acceptance cases below, and
`src/ownership/tests.rs` encodes the release cases.

This contract covers [roadmap milestone 5](../roadmap.md#5-define-ownership-and-resource-lifetimes):
which values copy or move, how shared and exclusive borrows work, and when
resources are released. It starts from the earlier
[list](numbers-and-collections.md#integer-lists), [text list](text-lists.md),
[list update](list-updates.md), and [dictionary](dictionaries.md) behavior, where
every value acts as an independent copy.

It builds on the contracts for [named records](records.md),
[recoverable errors](recoverable-errors.md), and [modules](modules.md), and does
not define them. See [relation to other contracts](#relation-to-other-contracts).

## In plain words

- **Values are copied.** Numbers, text, Booleans, lists, dictionaries, and plain
  records behave like a photocopy. Changing one copy leaves the others alone.
  This is how programs without resources work.
- **Resources are handed over.** A resource is like the only key to a door. One
  name holds it at a time. This name is its *owner*.
- **Look.** Unless a call says otherwise, a function only looks at what it is
  given.
- **Change.** `change name` lends it to a function that may change it. While the
  function runs, nothing else can use it.
- **Give.** `give name` hands a resource over for good. The old name cannot be
  used afterwards.
- **Release.** A resource is released when the block that owns it ends, whether
  the program finishes normally, returns early, or stops with an error.

In technical terms, looking is a shared borrow, changing is an exclusive borrow,
and giving is a move.

## Evidence

The rules argue from existing contracts and from the design of other languages.
No study was found that tests these words with Langible's readers, so the wording
is a hypothesis to evaluate with them.

- **Independent values.** The dictionary and list contracts already promise that
  updating one binding never changes another. The
  [compiler architecture](../architecture/compiler.md#boundaries) skips copies
  only where a program cannot tell the difference.
- **Second-class borrows.** Racordon et al. (2022) describe mutable value
  semantics, where values stay independent and, in the strictest form, references
  are created only at function boundaries and cannot be stored. This contract
  follows that model and adds one local, read-only view (D6).
- **Named parameter modes.** Swift names borrowing and consuming parameters with
  words (SE-0377) and has types that cannot be copied (SE-0390).
- **Borrow length.** Rust ends a borrow after its last use instead of at the end
  of its block, using a control-flow graph (RFC 2094, RFC 1211).
- **Release order.** Rust drops local variables in reverse order of declaration
  and drops the old value on assignment (Rust Reference, "Destructors").
- **Learning cost.** Crichton, Gray, and Krishnamurthi (2023) report that Rust
  learners could not connect Rust's compile-time rules with what a program does
  when it runs. This is the reason to keep ownership rules away from ordinary
  values.

## Proposal

A resource is declared, made, read, and updated with the forms of the
[records contract](records.md#proposal). The word `resource` before `record` is
the only addition.

```text
resource record Ticket
    owner: Text
end record

function label(ticket: Ticket) returns Text
    return owner of ticket
end function

function rename(change ticket: Ticket, name: Text) returns Boolean
    set owner of ticket to name
    return true
end function

function redeem(give ticket: Ticket) returns Text
    return owner of ticket
end function

var ticket = Ticket(owner: "Ana")
show label(ticket)
let renamed = rename(change ticket, "Ben")
show redeem(give ticket)
```

This prints `Ana`, then `Ben`. A later `show label(ticket)` is a check error,
because `ticket` was given away.

`change` also works on values that are already copied, so a function can update a
caller's list:

```text
function add_visitor(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end function

var visitors = ["Ana"]
show add_visitor(change visitors, "Ben")
show visitors
```

This prints `2`, then `["Ana", "Ben"]`.

A view gives a resource a second name for reading:

```text
let ticket = Ticket(owner: "Ana")
let seen = look ticket
show label(seen)
let used = redeem(give ticket)
```

This is accepted, because `seen` is not used after `ticket` is given away.

| Form | Where | Meaning |
| --- | --- | --- |
| `resource record Name` ... `end record` | Top level | Declare a record whose values are resources |
| `name: Type` | Parameter | The function looks at the value |
| `change name: Type` | Parameter | The function may change the caller's value |
| `give name: Type` | Parameter | The function takes ownership of a resource |
| `f(name)` | Argument | Lend `name` for looking |
| `f(change name)` | Argument | Lend `name` for changing |
| `f(give name)` | Argument | Hand the resource over |
| `let other = give name` | Declaration or `set` | Move the resource to another name |
| `let view = look name` | Declaration | A read-only view of a resource |
| `release name` | Statement | Release a resource now |

The [sentence forms](functions-and-control-flow.md#sentence-syntax) use the same
words: `Resource record Ticket:` closed by `End.`,
`Function redeem(give ticket: Ticket) returns Text:`, `Let seen be look ticket.`,
and `Release ticket.`

## Rules

### Resource records

- `resource record Ticket` ... `end record` declares a record as the
  [records contract](records.md#rules) defines it. Its values are resources, so
  they move instead of being copied. A record declared without `resource` is a
  plain record.
- The records rules for names, fields, making, reading, changing a field, and
  display apply unchanged. `Ticket(owner: "Ana")` makes a new resource.
  `owner of ticket` and `show ticket` only look at it.
- `set owner of ticket to name` changes one field in place. The resource keeps its
  owner, and nothing is released.
- Where the records contract copies a record or lets a list or dictionary hold
  one, the rules below apply to resources instead.

### Which values copy and which move

| Type | On a new name, call, or return |
| --- | --- |
| `Integer`, `Boolean`, `Text` | Copied |
| Lists and dictionaries | Copied as an independent snapshot |
| Plain records | Copied, field by field |
| Resources | Moved. There is exactly one owner |

- The compiler may move or share storage for a copied value when a program cannot
  observe the difference. This is never a language rule and never an error.
- A resource is moved by `give`, or by `return`, which needs no `give`. A new
  value, such as a construction or a function result, needs no `give` either.
- A resource cannot be a list item, a dictionary value, or a field of any record.
  `List of Ticket` and `Dictionary of Text to Ticket` are check errors.
- A resource record's fields hold copied values only, as the
  [field types](records.md#d6-field-types) already require. Reading a field copies
  it, so a field read never creates a borrow.
- Resources cannot be compared with `is`, like
  [other records](records.md#d8-equality).

### Look and change

- A parameter without a mark looks. It cannot be `set`, changed, or given away.
  Parameters behaved this way before this contract.
- A `change` parameter can be `set` and updated, including one field with
  `set owner of ticket to name`, and can be passed on with `change`. The caller's
  value has the new content when the function returns.
- `change` accepts a list, dictionary, record, or resource held by a `var` name
  or by a `change` parameter. It takes a name, never another expression.
- The argument mark must match the parameter mark.
- In one expression, a name written with `change` or `give` cannot appear a
  second time. An expression here means a whole initializer, `set` value,
  `show` value, condition, `return` value, loop source, or repeat count. It is also
  a whole `fail with` value, or the call on the first line of a `try` block. A `try`
  fallback belongs to the expression that holds it. The name on the left of `set`,
  including one after `of`, is not part of the expression.
- Collection stages cannot use `change` or `give`, so stages keep having no
  effect outside their own values.
- A `for each` loop over a list or dictionary keeps its snapshot, even when the
  body changes the source through `change`.
- A function with a `change` parameter must still return a value.
- If the function fails, the caller's value keeps every change made before the
  failure. See
  [values changed before a failure](recoverable-errors.md#values-changed-before-a-failure).

### Give

- After `give name`, `release name`, or a move into another name, the old name
  cannot be used. A `var` can be `set` to a new value and used again.
- The compiler does not evaluate conditions. If any path to a use has given the
  value away, the use is rejected. This covers `if` branches, the right side of
  `and` and `or`, a `lookup` or `try` fallback, the branches of a `try` block, and
  loop rounds.
- A resource given to a call that fails is still given away.
- A path that returns does not affect the code after its block.
- A loop body that gives away a resource declared outside the loop must give that
  name a new value before the next round, on every path that continues.

### Views and lifetimes

- `look name` creates a view of a resource. A view is declared with `let`. Its
  fields can be read, it can be passed to a parameter that looks, and it can be
  viewed again.
- A view cannot be given away, changed, returned, or stored in a list,
  dictionary, or record. There are no lifetime annotations.
- A view lasts from its declaration to the last line that can still use it.
  While it lasts, the owner cannot be changed, replaced with `set`, given away,
  or released.
- `look` needs a name. A view of a value without a name would outlive it.

### Release

- A resource is released when the block that owns it ends. Resources in one block
  are released in reverse order of declaration. A `give` parameter belongs to the
  function body and is released after the body's own resources.
- A loop body releases its resources at the end of every round.
- `release name` releases earlier. It is optional.
- `set` on a resource evaluates the new value first, then releases the old one.
- A resource that was given away is released by its new owner only.
- A resource made and not named is released when the expression that made it
  finishes.
- `return` evaluates its value, then releases every other resource the function
  still owns, innermost block first. `fail with` and `otherwise fail` do the same.
- A runtime error releases every resource still owned in each active block and
  each calling function, innermost first, then prints the error and exits one.
  This covers checked arithmetic, position and key errors, the call depth limit,
  output failures, and failures that no handler catches.
- Release is not promised when the process is killed or runs out of memory, or
  when the machine stops.
- In this contract, releasing cannot fail and runs no user code.

## Decisions

Each decision lists the approved option first, in bold. The other options are
kept as the alternatives considered.

### D1. What moves

1. **Resources move; every value that exists today stays copied.** No existing
   program changes, and readers meet ownership only when they use a resource. The
   cost is two categories to learn, and large copies stay the compiler's job to
   avoid.
2. Lists and dictionaries move, and copying is written `copy of scores`. Costs
   become visible, but `let copy = scores` followed by a use of `scores` stops
   compiling.
3. Everything except `Integer`, `Boolean`, and `Text` is shared by reference. No
   copies and no moves, but updating one name changes another, which contradicts
   the list and dictionary contracts.

### D2. The first resource

No current type needs to be released, so the move rules need one to be testable.

1. **Resource records declared in source, with no release code.** Needs only the
   records contract, with no I/O and no errors. Release has no visible effect yet,
   so release order is tested on the compiler's intermediate representation.
   External resources arrive with milestones 6 and 7 and reuse these rules.
2. Resource records with an `on release` block that can `show`. Release becomes
   visible and testable by output, but `end` starts running code that the reader
   cannot see at that line.
3. A built-in text file writer. A real use, but it pulls file paths, I/O, and
   recoverable errors from milestone 7 into this one.
4. No resource yet. Implement only `change` (D4) and leave moves unimplemented.
   The roadmap's use-after-move check could not run.

### D3. Where the marks are written

1. **`change` and `give` on both the parameter and the argument, with no mark for
   looking.** A reader sees at the call that a value changes or goes away. The
   cost is a repeated word.
2. On the parameter only. Shorter calls, but the reader must find the function to
   learn whether a value survives the call.
3. Symbols such as `&` and `&mut`. Familiar to Rust programmers only.

### D4. What `change` accepts

1. **Lists, dictionaries, records, and resources.** Lets a function update a
   collection without returning and reassigning it, and makes borrow conflicts
   testable before records exist. It adds a second way to change a binding besides
   `set`. Because every function must return a value, some will return one that
   the caller does not need.
2. Resources only. Lists and dictionaries keep `set` as their only update, but
   resource changes would still need `change`.
3. No `change`. Every function returns the new value. Simple, but a resource would
   have to be given and returned to be updated.
4. Also allow `Integer`, `Text`, and `Boolean`. Uniform, with no program asking
   for it.

### D5. Moving between names

1. **`let other = give name`.** Every handover except `return` is written the same
   way. Bare `let other = name` is a check error for a resource.
2. `let other = name` moves. Less typing, but a plain declaration would then copy
   a list and remove a ticket, depending on a type the line does not show.

### D6. Stored views

1. **Local read-only views of resources, never stored or returned.** Covers naming
   a resource twice, and every rule can be stated without lifetime annotations.
2. Borrows only for the length of a call. Smaller, and no reference can outlive
   its owner by construction, so that roadmap check would have no cases.
3. References that can be stored and returned, with lifetime annotations. Most
   expressive, and the hardest to explain to Langible's readers.

### D7. How long a view lasts

1. **Until the last line that can use it.** The fix for a conflict is always to
   move a use earlier. Needs liveness analysis.
2. Until the end of its block. Easier to state, but a view declared at top level
   would stop its owner from ever being given away.

### D8. Using a name twice while changing it

1. **Reject a second mention anywhere in the same expression.** One short rule,
   and the result never depends on evaluation order. It rejects some safe lines,
   which a `let` line fixes.
2. Reject only a second mention in the same call. Accepts more, but
   `set items to items adding bump(change items)` would need a rule for which
   content of `items` is extended.
3. Pass a snapshot to the second use. Never an error, but the reader cannot tell
   which content the second use sees.

### D9. When resources are released

1. **At the end of the owning block, with an optional `release name`.** The `end`
   line marks the release, and error exits follow the same rule.
2. At the end of the block only. One less statement, but releasing early needs a
   function that takes ownership and does nothing.
3. After the last use. Releases sooner, but the reader cannot point at a line.
4. Require `release` on every path. Visible, but repetitive, and error exits would
   still release automatically.

### D10. Where ownership is checked

1. **A typed intermediate representation used for the ownership checks only.**
   Code generation keeps reading the typed tree, and Rust's own scope rules
   release values. The two must agree on release points, which tests must cover.
2. Generate code from the intermediate representation. One source of truth and
   closer to a future native backend, but the generated Rust would have to
   rebuild loops from basic blocks, with a cost to build times and runtime that
   has not been measured.
3. Extend the current tree walk. Possible while loops and branches stay
   structured, but view liveness, early returns, and error exits would each be
   handled separately. The roadmap calls for the representation.

### Clarification: values changed before a failure

This is a clarification, not a new decision. This contract always assumed that
changes made through `change` stay when a function fails. That follows from D4,
because `change` works on the caller's value itself and not on a copy, and
nothing in either contract undoes a change. Recoverable errors now states
[the same rule](recoverable-errors.md#clarification-values-changed-before-a-failure).

### Clarification: `change` marks

These points were settled before `change` was implemented. They are clarifications,
not new decisions.

- An error about a mark that must be removed or cannot be used points at the mark.
  Every other ownership error points at the name. The error for a second mention
  points at the later of the two mentions, whether or not it carries the mark.
- A line break can follow the marked name, as it can follow any argument. It cannot
  come between the mark and the name.
- When `change` is followed by a value other than a name, or a call to a `change`
  parameter receives an unmarked value without a name, the error is
  `'change' needs the name of a 'var' binding; store the value with 'var' first`.
  Words that can follow a binding named `change`, such as `is` and `adding`, keep
  their meaning.
- `change` on an `Integer`, `Text`, or `Boolean` parameter is the same error as on an
  argument, at the mark in the declaration.
- `quotient` and `remainder` take no marks. The error is the one for a function that
  does not change its argument.
- An argument is checked in this order: whether its mark fits the type of the named
  value, its type, whether the marks match, and whether the name can be changed.
- Loop names, collection items, names declared by `read`, and names after `as` in a
  `try` block are fixed, so `change` reports them as immutable bindings.
- `set` on a parameter without a mark keeps its current message.
- The path of a `read ... from file` statement is a whole expression.

### Clarification: resources

These points were settled before resource records were implemented. They are
clarifications, not new decisions.

Where resources can be:

- A function cannot fail with a resource record, and neither can a top-level
  `fail with`. The errors are
  `a function cannot fail with a Ticket; a failure is copied, so use a plain record`,
  at the record name, and
  `cannot fail with a Ticket; a failure is copied, so use a plain record`, at the
  value.
- A dictionary follows the list rule:
  `a dictionary cannot hold a Ticket; keep each Ticket in its own name`. An error
  about a type such as `List of Ticket` points at the record name.
- A `try` fallback cannot be the bare name of a resource, because a fallback has no
  place for `give`. The error is
  `a fallback cannot hand over 'ticket'; use a 'try' block instead`.

Marks and names:

- A `give` parameter behaves as `let` in the body. It can be given away, looked at,
  released, and returned, but not changed or `set`.
- `give` followed by a value other than a name is
  `'give' needs the name of a resource; a new value needs no 'give'`.
- When a call uses the other mark, the error names the mark that the parameter
  needs: `'redeem' takes ownership of 'ticket'; write 'give ticket'` or
  `'rename' changes 'ticket'; write 'change ticket'`, at the mark.
- `give` on a parameter that is not a resource is the same error as on an argument,
  at the mark in the declaration.
- `set` cannot store a view:
  `a view cannot be stored with 'set'; declare it with 'let'`. The error for
  `var seen = look ticket` points at `seen`.
- A view that is changed, or updated with `set`, is
  `cannot change 'seen'; it only looks at 'ticket', so change 'ticket' instead`. A
  view passed without a mark to a `change` or `give` parameter gets the error for
  changing it or giving it away. A bare `let other = seen` is
  `cannot copy 'seen'; it only looks at 'ticket', so write 'look seen'`.
- In these errors, the owner of a view of a view is the resource itself.
- `release` on a value that is not a resource is
  `'release' is only for resources; a text list is copied, so remove this line`. On
  a view it is
  `cannot release 'seen'; it only looks at 'ticket', so write 'release ticket'`, and
  on a lent name it is
  `cannot release 'ticket'; it was only lent to this function, so declare the parameter as 'give ticket: Ticket'`.
- `release` starts a statement only when a word follows it.

Following values through a program:

- `release` has the same path rules as `give`, with `may have been released` and
  `is released inside a loop` in the messages.
- The error for a loop points at the name that was given away or released. It is
  reported on every path that starts another round, even when no round uses the
  name again.
- A view that is read in a line, or in the first line of a block, lasts until that
  whole line has finished. `rename(change ticket, label(seen))` is therefore an
  error, as is replacing `ticket` in a line that reads `seen`.
- These checks run after every other check of the same file. If a file has several
  such errors, the first one in the file is reported. Code that no path reaches is
  not checked.

Release:

- A resource that is given to a call belongs to that call from the moment the call
  starts. If a later argument of the same call stops the program, the resource is
  released first, before the resources that have names.
- For a resource without a name, the expression that made it is the whole expression,
  in the sense of [look and change](#look-and-change). A part that has its own end
  releases it at that end: the right side of `and` and `or`, a fallback, a
  dictionary entry, each side of `adding`, `changing`, and `removing`, and the source
  and stages of a `from` block.

## Migration

No existing valid program changes meaning or becomes an error. `let copy = scores`
still makes a copy, unmarked parameters still look, and `for each` still keeps a
snapshot. No existing test changes.

The language contracts change in these ways:

| Current statement | Change |
| --- | --- |
| [Functions](functions-and-control-flow.md#scopes-and-values): parameters behave as `let` | `change` parameters can be `set` and updated |
| [Functions](functions-and-control-flow.md#scopes-and-values): lists cross function boundaries as snapshots, with no reference parameters | A `change` argument updates the caller's value |
| [Dictionaries](dictionaries.md#updates): `set` is the only way to change a binding | A call with `change name` can also change it |
| [Functions](functions-and-control-flow.md#value-functions): calls from collection stages add no external change | Holds only because stages reject `change` and `give` |
| [Language syntax](language-syntax.md#selected-declarations-and-updates): ownership and mutation need further decisions | This contract supplies them |
| [Records](records.md#changing): only a `var` record can have a field changed | A record held by a `change` parameter can too |
| [Records](records.md#values-and-types): passing a record to a function never lets a change reach another binding | A `change` argument does |
| Every type is copied | Resource types are not. They are new, so no program is affected |

`change`, `give`, `look`, `release`, and `resource` are contextual, so bindings
and functions with these names keep working:

- In an argument, `change` and `give` are marks only when followed by a name and
  then `,` or `)`. `f(change)`, `f(change - 1)`, and `f(give(x))` keep their
  meaning.
- In a parameter, they are marks only when followed by a name and then `:`.
- A statement declares a resource record only when its first words are
  `resource record` or `Resource record`.
- `give name` and `look name` are also read as a whole declaration or `set`
  value, and `release name` as a whole statement.

All of these forms were errors before this contract.

The error for an unknown statement also lists `release` and `resource record`
among the statements it expected.

A later contract that lets records or collections hold resources would need
rules for moving part of a value. None are assumed here.

## Implementation

### Stages

| Stage | New responsibility |
| --- | --- |
| Parser | Parameter and argument marks, `look`, `release`, resource declarations |
| Checker | Mark matching, `var` requirement, resource placement, second mentions, stage restrictions |
| Lowering (new) | Build a typed intermediate representation from the typed tree |
| Ownership check (new) | Which names still hold a value, how long views last, where releases happen |
| Code generation | Emit marks as Rust borrows and moves |

The rules that need no flow analysis, which are marks, `var`, placement, second
mentions, and stages, stay in the checker.

The intermediate representation is needed as soon as `give` is accepted, because
whether a name still holds a value must then be joined across branches and loop
rounds. It holds, per function and for top level, basic blocks of typed
operations (read, lend, give, assign, release), a terminator for each block
(jump, branch, return, or failure), an exit edge from every operation that can
fail, and the source position of each operation. The ownership check runs forward
for what each name holds and backward for view liveness. `check` runs it and
still starts no backend.

Every program that passes `check` must compile with `rustc`. The Langible rules
must therefore be at least as strict as Rust's on the generated code. A
rejection by `rustc` is a compiler defect, not a user diagnostic.

### Effects on current copy avoidance

A `change` argument counts as an update wherever the generator looks for updates:
choosing a `mut` binding, and deciding whether `for each` can borrow its source.
The in-place dictionary and list updates stay valid because of the second-mention
rule. Returning a `change` parameter copies it, as returning a parameter does now.
A `change` parameter is a Rust `&mut`, so `set` and the in-place updates need a
different form for it than for a local.

### Order of implementation

1. `change` on lists, dictionaries, and plain records, without a new representation.
2. The intermediate representation, with no change to any program.
3. Resource records, `give`, views, and `release`.

The [compiler architecture](../architecture/compiler.md#ownership-check) describes
the result.

## Acceptance cases

The cases use `label`, `rename`, `redeem`, and `add_visitor` from the
[proposal](#proposal). In the tables, ` / ` separates lines, `ticket` is a `var`
holding a `Ticket` unless the program says otherwise, and `L:C` is the line and
column of the earlier operation. Diagnostics follow the existing
`<path>:<line>:<column>: error: <message>` form and point at the rejected use.

### Accepted

| Case | Expected outcome |
| --- | --- |
| `show label(ticket)` twice | Both print the owner |
| `let second = give ticket` / `show label(second)` | Prints the owner |
| A function makes a `Ticket`, names it, and returns it | The caller owns it |
| `set ticket to renew(give ticket)`, where `renew` takes and returns a `Ticket` | Accepted |
| `redeem(give ticket)` in every branch of an `if`, with no later use | Accepted |
| A branch gives `ticket` away and returns; code after the `if` uses it | Accepted |
| In a loop body, give `ticket` away, then `set` it to a new one | Accepted |
| Give `ticket` away, `set` it, then `label(ticket)` | Prints the new owner |
| `rename(change ticket, "Ben")`, then `label(ticket)` | `Ben` |
| `add_visitor(change visitors, "Ben")` on `["Ana"]`, then `show visitors` | `["Ana", "Ben"]` |
| `show ticket`, then `label(ticket)` | `Ticket(owner: "Ana")`, then `Ana` |
| `set owner of ticket to "Ben"`, then `label(ticket)` | `Ben` |
| A function with `change visitors: List of Text` adds `"Ben"`, then fails; the `otherwise` branch shows `visitors` | `["Ana", "Ben"]` |
| Copy `visitors`, change the copy through `change`, `show` the original | Original unchanged |
| `for each name in visitors` whose body passes `change visitors` | The loop sees the snapshot |
| `let seen = look ticket` / `label(seen)` / `redeem(give ticket)` | Accepted |
| `set total to total + add_visitor(change visitors, "Cai")` | Accepted |
| Bindings and functions named `change`, `give`, `look`, `release`, `resource` | Existing programs still work |

### Rejected: use after giving away

| Program | Diagnostic |
| --- | --- |
| `show redeem(give ticket)` / `show label(ticket)` | `'ticket' was given away at L:C and cannot be used again; use it before that line` |
| `show redeem(give ticket)` / `show redeem(give ticket)` | `'ticket' was given away at L:C and cannot be used again; use it before that line` |
| `if ready` / `show redeem(give ticket)` / `end` / `show label(ticket)` | `'ticket' may have been given away at L:C; use it only in the branches that keep it` |
| `repeat 2 times` / `show redeem(give ticket)` / `end` | `'ticket' is given away inside a loop, so the next round would not have it; 'set' a new value before the round ends` |
| `release ticket` / `show label(ticket)` | `'ticket' was released at L:C; use it before that line` |
| `let second = ticket` | `cannot copy 'ticket'; a Ticket has one owner, so write 'give ticket' to hand it over or 'look ticket' to look at it` |
| `show redeem(ticket)` | `'redeem' takes ownership of 'ticket'; write 'give ticket'` |
| `show label(give ticket)` | `'label' only looks at this argument; remove 'give'` |
| `give visitors` to any function | `'give' is only for resources; a text list is copied, so remove 'give'` |
| `let all = [ticket]` | `a list cannot hold a Ticket; keep each Ticket in its own name` |
| A function with `ticket: Ticket` calls `redeem(give ticket)` | `cannot give away 'ticket'; it was only lent to this function, so declare the parameter as 'give ticket: Ticket'` |

### Rejected: conflicting borrows

| Program | Diagnostic |
| --- | --- |
| `show add_visitor(visitors, "Ben")` | `'add_visitor' changes 'visitors'; write 'change visitors'` |
| `show label(change ticket)` | `'label' does not change this argument; remove 'change'` |
| `let visitors = ["Ana"]` / `show add_visitor(change visitors, "Ben")` | `cannot change immutable binding 'visitors'; declare it with 'var' or 'Let ... start at' to allow updates` |
| `show add_visitor(change visitors, first item in visitors)` | `'visitors' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first` |
| `set totals to totals adding add_total(change totals, 1)`, where `add_total` changes an integer list and returns an `Integer` | `'totals' is being changed here, so it cannot be used again in the same expression; store what you need with 'let' first` |
| A function takes two tickets, one `give` and one looking, and is passed `give ticket, ticket` | `'ticket' is being given away here, so it cannot be used again in the same expression; store what you need with 'let' first` |
| A function with `visitors: List of Text` passes `change visitors` | `cannot change 'visitors'; it was only lent for looking, so declare the parameter as 'change visitors: List of Text'` |
| `show add_visitor(change ["Ana"], "Ben")` | `'change' needs the name of a 'var' binding; store the value with 'var' first` |
| `let seen = look ticket` / `show rename(change ticket, "Ben")` / `show label(seen)` | `cannot change 'ticket' while 'seen' is looking at it; use 'seen' for the last time before this line` |
| `change` or `give` inside a `from` stage | `a collection stage cannot change or give away a value; do it before the 'from' block` |
| `change total` where `total` is an `Integer` | `'change' is not used for integer values; return the new value instead` |
| `let seen = look ticket` / `show redeem(give seen)` | `cannot give away 'seen'; it only looks at 'ticket', so write 'give ticket'` |
| `var seen = look ticket` | `a view cannot be updated; declare 'seen' with 'let'` |
| `look visitors` | `'look' is only for resources; a text list is copied, so remove 'look'` |

### Rejected: a view outliving its owner

| Program | Diagnostic |
| --- | --- |
| `let seen = look ticket` / `show redeem(give ticket)` / `show label(seen)` | `cannot give away 'ticket' while 'seen' is looking at it; use 'seen' for the last time before this line` |
| `let seen = look ticket` / `release ticket` / `show label(seen)` | `cannot release 'ticket' while 'seen' is looking at it; use 'seen' for the last time before this line` |
| `let seen = look ticket` / `set ticket to Ticket(owner: "Cai")` / `show label(seen)` | `cannot replace 'ticket' while 'seen' is looking at it; use 'seen' for the last time before this line` |
| A function makes `ticket`, then `let seen = look ticket` / `return seen` | `cannot return 'seen'; it only looks at 'ticket', which is released when this function ends, so return 'ticket' instead` |
| A function with `ticket: Ticket` does `let seen = look ticket` / `return seen` | `cannot return 'seen'; it only looks at 'ticket', so declare the parameter as 'give ticket: Ticket' and return 'ticket'` |
| A function with `ticket: Ticket` does `return ticket` | `cannot return 'ticket'; it was only lent to this function, so declare the parameter as 'give ticket: Ticket'` |
| `let seen = look Ticket(owner: "Ana")` | `'look' needs the name of a resource; store the value with 'let' first` |

### Release

These are checked on the intermediate representation, because a resource record's
release prints nothing (D2). Runtime cases also check output and exit status.

| Case | Expected outcome |
| --- | --- |
| Two resources named in one block | Released in reverse order |
| `return` from a nested block | Every owned resource except the result is released first |
| Resource named in a loop body | Released once per round |
| Given in one branch only | Released at the end of the block on the other paths only |
| `release name` | Released there and not again at `end` |
| Division by zero two calls deep with resources at each level | Releases innermost first, then the usual runtime error and exit one |

## Relation to other contracts

- **[Records](records.md)** have named fields and are copied like other values. A
  resource record is a record declared with `resource`, under the rules in
  [resource records](#resource-records).
- **[Recoverable errors](recoverable-errors.md)** leave a block like `return`
  does, so the same release rules apply. Changes already made through `change`
  stay, which a program can see once it continues after a failure. A function
  cannot declare a resource record after `or fails with`. See the
  [clarification](#clarification-resources).
- **[Modules](modules.md)** treat parameter marks as part of an exported
  function's signature. A `use` line can list a resource record like any record.

## Out of scope

Release code written in Langible, releases that can fail, files and other external
resources, resources inside collections or records, moving a field out of a
record, stored or returned references, lifetime annotations, shared ownership,
functions without a result, threads, unsafe operations, and native interop. No
performance claim is made.

## References

- Racordon, Shabalin, Zheng, Abrahams, and Saeta, "Implementation Strategies for
  Mutable Value Semantics", Journal of Object Technology 21(2), 2022.
- Crichton, Gray, and Krishnamurthi, "A Grounded Conceptual Model for Ownership
  Types in Rust", OOPSLA 2023.
- Swift Evolution SE-0377, "`borrowing` and `consuming` parameter ownership
  modifiers", and SE-0390, "Noncopyable structs and enums".
- Rust RFC 2094, non-lexical lifetimes, and RFC 1211, mid-level IR.
- The Rust Reference, "Destructors".
