# Named records

Status: implemented language contract, 2026-12-27. The creator approved the
recommended option of each decision, D1 to D9, before implementation.
`tests/records.rs` encodes the acceptance cases below.

This contract extends the [functions and control-flow contract](functions-and-control-flow.md),
the [dictionary contract](dictionaries.md), and the [text lists contract](text-lists.md).
It is the first of three contracts for [roadmap milestone 4](../roadmap.md#4-model-larger-programs-and-typed-errors).
[Recoverable errors](recoverable-errors.md) use records to describe a failure,
and [modules](modules.md) share them between files. The
[worked example](modules.md#worked-example) uses all three.

## Problem

A program that tracks a student's name and score has to keep two values side by
side, or use a dictionary whose values all have one type. The
[score report](score-report.md) fits because it needs one number per name. Adding
a class or an attendance flag would need a second dictionary with the same keys,
and nothing checks that the two stay in step.

## Evidence

No study compares record wordings with Langible's readers, so the wording below
is a hypothesis for a later [reader session](../development/reader-session.md).
It rests on forms the project already has, and on one precedent.

- `length of scores` already uses `of` to ask a value for something it has.
- `Set name to expression.` is the only way to change a binding.
- Parameters already pair a name with a type as `score: Integer`.
- AppleScript, which also aims at English-like code, reads a record's property as
  `product of myRecord` and changes it with
  `set product of myRecord to "pencil"`.

## Proposal

```text
record Student
    name: Text
    score: Integer
end record

var ana = Student(name: "Ana", score: 91)
let before = ana
set score of ana to 95

show score of ana
show ana
show before
```

This prints `95`, then `Student(name: "Ana", score: 95)`, then
`Student(name: "Ana", score: 91)`.

The sentence form has the same meaning:

```text
Record Student:
    name: Text
    score: Integer
End.

Let ana start at Student(name: "Ana", score: 91).
Set score of ana to 95.
Show score of ana.
```

| Form | Meaning |
| --- | --- |
| `record Name` ... `end record` | Declare a record and its fields |
| `Record Name:` ... `End.` | Sentence form of the same declaration |
| `field: Type` | One field, on its own line inside a declaration |
| `Name(field: value, field: value)` | Make a record |
| `field of record` | Read one field |
| `set field of name to value` | Change one field of a `var` record |
| `Set field of name to value.` | Sentence form of the same update |

## Rules

### Declaring

- Records are declared at top level. A record can be used before its declaration,
  as a function can.
- A record has at least one field. Each field is on its own line, with no period
  in either form, and field names within a record are distinct.
- A field holds an `Integer`, `Text`, `Boolean`, `List of Integer`, or
  `List of Text`, under D6.
- A record name starts with a capital letter, under D2. It cannot be `Text`,
  `Integer`, `Boolean`, `List`, or `Dictionary`, and it cannot match a function,
  another record, or a visible binding. When two functions or records share a
  name, the later one is reported. A binding that repeats a record name is
  reported at the binding, wherever the record is declared.
- Record names are resolved before statements are checked, so an unknown record
  is reported first, at the first place the program mentions it.
- When an unknown record name is `Int`, `Number`, `Num`, `String`, `Str`, or
  `Bool`, or differs from `Integer`, `Text`, or `Boolean` only in letter case, the
  message adds the built-in type it most likely means, for example
  `unknown record 'Int'; did you mean 'Integer'?`. Other names keep the plain
  message.
- Field names belong to their record. A field can share its name with a binding,
  a parameter, or a field of another record.

### Making

- `Student(name: "Ana", score: 91)` gives every field exactly one value. Fields
  can be written in any order. Values are evaluated in the order written.
- Line breaks are allowed after `(`, after each comma, and before `)`, as in
  calls.
- There are no default values. A missing, repeated, or unknown field is a check
  error. When several fields are missing, the error names the first in
  declaration order.
- Every value needs its label. `Student("Cai", 84)` and `Student()` are check
  errors, and so is an unlabelled value after a labelled one.

### Reading

- `score of ana` has the type declared for that field.
- After `of`, write a record name, a list read (`first item in`, `last item in`,
  or `item at position ... in`), or an expression in parentheses. So
  `name of first item in students` and `score of (lookup "Ana" in roster otherwise ana)`
  are both accepted. A call needs the parentheses too, as in
  `score of (find_student("Ana"))`.
- A field read groups like `length of`: `score of ana + 5` adds five to the
  score.
- A field that holds a list can be used directly where a list name can:
  `length of marks of ana`, `first item in marks of ana`, and
  `item at position 2 in marks of ana`.
- `length of road` is a list length when `road` is a list, and a field read when
  `road` is a record. The checker chooses from the type, as it does for
  [list updates](list-updates.md#rules). `length of` also accepts the list reads
  above, because an item can be a record with a field named `length`.

### Changing

- `set score of ana to 95` needs a `var` binding, or one declared with
  `Let ... start at`. Parameters and loop items cannot be updated, as today. The
  [ownership contract](ownership.md#look-and-change) adds parameters declared with
  `change`.
- The new value is evaluated first, using the current values, then the field is
  replaced. The value must have the field's type.
- Only a field of a named binding can be changed. To change a record inside a
  dictionary, copy it out, change the copy, and use `changing`.

### Values and types

- Records are values. `let before = ana` keeps its own copy, passing a record to
  a function or returning one never lets a change reach another binding, and a
  `for each` loop keeps its snapshot. This matches lists and dictionaries. The
  [ownership contract](ownership.md#look-and-change) adds one exception: an argument
  marked with `change` lets the function change the caller's record. It also adds
  [`resource record`](ownership.md#resource-records), whose values move instead of
  being copied.
- Two records have the same type only when they come from the same declaration.
  Matching fields are not enough.
- A record name can be written wherever `Text` can be a type: parameters,
  results, `List of Student`, `Dictionary of Text to Student`,
  `Dictionary of Text to List of Student`, `empty List of Student`, and
  `empty Dictionary of Text to Student`. It cannot be a dictionary key type.
- Every list and dictionary operation works on records except pipelines, which
  still need a `List of Integer`.
- `[]` stays a `List of Integer`. Where a `List of Student` is needed, the check
  error suggests `empty List of Student`.
- `is` and `is not` do not compare records, under D8.

### Names

- `record`, `Record`, and `of` stay contextual. A statement starts a record only
  when `record` or `Record` is its first word. A call-shaped expression makes a
  record only when its name starts with a capital letter and its first argument
  is `field:`.
- Every form that works today keeps its meaning. `lookup of in scores otherwise 0`
  still looks up a key held in a binding named `of`.

## Decisions

Each decision lists the approved option first, in bold. The other options are
kept as the alternatives considered.

### D1. Declaring a record

1. **`record Student` ... `end record`, one `name: Type` line per field.** Reuses
   the parameter spelling and the labelled block. The dictionary contract kept
   the word "record" free for this.
2. `Student has name: Text, score: Integer`. Shorter and close to a sentence, but
   long records become one long line, and it is a statement with no leading
   keyword.
3. No declaration. A record's shape comes from its first use, so a misspelled
   field silently makes a new shape.

### D2. Record names

1. **Require a capital first letter.** `Student` then looks like `Text` and
   `Integer` and unlike a binding. It also keeps today's error for `integer`
   written in lowercase, which would otherwise read as an unknown record.
2. Allow any name. One rule fewer, but `student(name: "Ana")` looks like a call,
   and a program can hold `student` the record and `student_1` the value.

### D3. Making a record

1. **`Student(name: "Ana", score: 91)`.** Every value is labelled, the closing
   parenthesis is clear inside lists and calls, and `name:` repeats the
   declaration.
2. `Student with name "Ana", score 91 end`. Reads more like a sentence, but a list
   of records needs an `end` for each item, and commas separate both fields and
   items.
3. `Student("Ana", 91)`. Shortest, but a reader must look up the declaration to
   know what `91` is, and swapping two fields of one type is not caught.

### D4. Reading a field

1. **`score of ana`.** Matches `length of scores`.
2. `ana.score`. Common in other languages, but the period already ends a sentence.
3. `ana's score`. Natural English, but it needs an apostrophe in the grammar and
   reads badly after names that end in `s`.

### D5. Changing a field

1. **`set score of ana to 95`.** The words match the read, and `set` keeps its
   meaning: only the binding after `of` changes.
2. `set ana to ana changing score to 95`. Matches dictionary updates and works
   inside an expression. It repeats the name, and `changing score` would mean a
   field name here but a key held in `score` for a dictionary.
3. Accept both. No case is awkward, but there are two spellings for one meaning,
   which the [plain wording contract](plain-wording.md#d1-equality-wording)
   avoided.

Under the first option, a function that returns a changed copy of a parameter
copies it into a `var` first.

### D6. Field types

1. **The types a dictionary value has today.** This covers a roster and a failure
   description, and a record can never contain itself.
2. Also allow records, lists of records, and dictionaries, as long as no record
   contains itself directly or through other records. This models a class with a
   list of students in one value. It adds a check for loops between declarations
   and chained reads such as `city of address of ana`.
3. Allow anything, including `children: List of Folder` inside `Folder`. This
   models trees, but showing or copying a deep one could exhaust the stack, so it
   needs a depth rule.

Moving from the first option to the second later breaks no program.

### D7. Records in lists and dictionaries

1. **Allow `List of Student` and `Dictionary of Text to Student` now.** The
   worked example needs a list of students, and a record that cannot be collected
   does not replace parallel lists.
2. Allow records only as single values first. A smaller change, but it does not
   reach the milestone's target.

### D8. Equality

1. **Defer.** `ana is ben` stays a check error, and a program compares the fields
   that matter: `name of ana is name of ben`. Lists and dictionaries do not
   compare yet either, and one later contract can settle all three.
2. Compare field by field when both records have one type and no list fields.
   Useful for tests, but adding a list field to a record would then break
   comparisons elsewhere.

### D9. Display

1. **Show the form that makes the record: `Student(name: "Ana", score: 91)`.**
   Fields appear in declaration order, and text is quoted with source escapes as
   in lists and dictionaries.
2. `{name: "Ana", score: 91}`. Shorter, but it looks like a dictionary, and a
   reader cannot tell a `Student` from a `Teacher`.
3. Reject `show` on a record. The program must show each field.

## Acceptance cases

Cases in this section follow this declaration, and start at line 7:

```text
record Student
    name: Text
    score: Integer
end record
var ana = Student(name: "Ana", score: 91)
let ben = Student(name: "Ben", score: 72)
```

Diagnostics omit the leading file path. A `/` separates lines of a program or
its output.

### Accepted programs

| Program | Expected output |
| --- | --- |
| `show ana` | `Student(name: "Ana", score: 91)` |
| `show Student(score: 84, name: "say \"hi\"")` | `Student(name: "say \"hi\"", score: 84)` |
| `show score of ana` | `91` |
| `show name of ana` | `Ana` |
| `show score of ana + 5` | `96` |
| `show name of ana is "Ana"` | `true` |
| `let old = ana` / `set score of ana to 95` / `show score of old` / `show score of ana` | `91` / `95` |
| `set score of ana to score of ana + 1` / `show score of ana` | `92` |
| `Set score of ana to 95.` / `Show score of ana.` | `95` |
| `let score = 1` / `show score of ana + score` | `92` |
| `show [ana, ben]` | `[Student(name: "Ana", score: 91), Student(name: "Ben", score: 72)]` |
| `show name of last item in [ana, ben]` | `Ben` |
| `for each student in [ana, ben]` / `show name of student` / `end for` | `Ana` / `Ben` |
| `show dictionary 1 to ben end` | `{1 to Student(name: "Ben", score: 72)}` |
| `let roster = dictionary "Ana" to ana end` / `show score of (lookup "Ana" in roster otherwise ben)` | `91` |
| `show empty List of Student` | `[]` |
| `show length of [ana, ben]` | `2` |

These programs also run as described:

- A function takes and returns a `Student`, and changes a copy. The caller's
  record is unchanged.
- A loop over `[ana]`, stored in a `var`, sees its snapshot when the body updates
  that `var`.
- A record with a field `marks: List of Integer` supports `length of marks of ana`
  and `set marks of ana to marks of ana adding 7`.
- A record with a field named `length` supports `length of road`.
- A function placed above the declaration uses `Student` in its signature.
- Bindings named `record`, `of`, and `name`, a function named `Record`, and every
  existing example keep their behavior.

### Check errors

| Program | Expected diagnostic |
| --- | --- |
| `show age of ana` | `7:6: error: 'Student' has no field 'age'; its fields are: name, score` |
| `let n = 5` / `show score of n` | `8:15: error: expected a record, found integer` |
| `show score of 5` | `7:15: error: expected a record name, a list read, or a parenthesized expression after 'of'` |
| `show Student(name: "Cai")` | `7:6: error: 'Student' needs a value for 'score'` |
| `show Student(name: "Cai", age: 9)` | `7:27: error: 'Student' has no field 'age'; its fields are: name, score` |
| `show Student(name: "Cai", name: "Dee")` | `7:27: error: field 'name' already has a value` |
| `show Student(name: "Cai", score: "84")` | `7:34: error: expected integer, found text` |
| `show Student("Cai", 84)` | `7:6: error: 'Student' is a record; label each value, as in 'Student(name: ...)'` |
| `show Course(title: "Art")` | `7:6: error: unknown record 'Course'` |
| `set score of ben to 80` | `7:14: error: cannot update immutable binding 'ben'; declare it with 'var' or 'Let ... start at' to allow updates` |
| `set score of ana to "95"` | `7:21: error: expected integer, found text` |
| `set ana to 5` | `7:12: error: expected Student, found integer` |
| `show ana is ben` | `7:10: error: cannot compare Student with Student; 'is' compares integers, text, or Booleans` |
| `show [ana, 5]` | `7:12: error: expected Student, found integer` |
| `show Student()` | `7:6: error: 'Student' is a record; label each value, as in 'Student(name: ...)'` |
| `show Student(name: "Cai", 84)` | `7:27: error: expected a field name and ':' before the value` |
| `show score of max(ana)` | `7:15: error: expected a record name, a list read, or a parenthesized expression after 'of'` |
| `set score of first item in [ana] to 5` | `7:20: error: expected 'to' after update target` |
| `set age of ana to 9` | `7:5: error: 'Student' has no field 'age'; its fields are: name, score` |
| `let Student = 5` | `7:5: error: name 'Student' is already declared` |
| `show from one in [ana]` / `take 1` / `end` | `7:18: error: expected integer list, found List of Student` |
| `var group = [ana]` / `set group to []` | `8:14: error: expected List of Student, found integer list; write 'empty List of Student' for an empty list` |

Each of these is a complete program:

| Program | Expected diagnostic |
| --- | --- |
| `record student` / `name: Text` / `end record` | `1:8: error: record names start with a capital letter, such as 'Student'` |
| `record Text` / `name: Text` / `end record` | `1:8: error: 'Text' is a built-in type and cannot name a record` |
| `record Student` / `end record` | `1:8: error: record 'Student' needs at least one field` |
| `record Student` / `name: Text` / `name: Text` / `end record` | `3:1: error: name 'name' is already declared` |
| `record Point` / `x: Integer` / `y: Integer` / `z: Integer` / `end record` / `show Point(y: 1)` | `6:6: error: 'Point' needs a value for 'x'` |
| `record Student` / `name: Text` / `end record` / `function Student() returns Integer` / `return 1` / `end function` | `4:10: error: name 'Student' is already declared` |
| `record Student` / `friends: List of Student` / `end record` | `2:10: error: a field holds Integer, Text, Boolean, List of Integer, or List of Text` |
| `if true` / `record Student` / `name: Text` / `end record` / `end if` | `2:1: error: records can only be declared at top level` |
| `record Student` / `name: Text` / `end function` | `3:1: error: this 'end function' closes a 'record' opened at 1:1` |
| `function f(s: Student) returns Integer` / `return 1` / `end function` | `1:15: error: unknown record 'Student'` |
| `function f(n: Int) returns Integer` / `return n` / `end function` | `1:15: error: unknown record 'Int'; did you mean 'Integer'?` |
| `function f(s: String) returns Integer` / `return 1` / `end function` | `1:15: error: unknown record 'String'; did you mean 'Text'?` |
| `function f(b: BOOLEAN) returns Integer` / `return 1` / `end function` | `1:15: error: unknown record 'BOOLEAN'; did you mean 'Boolean'?` |

## Migration

No existing program changes meaning, because each new form was a syntax error
before this contract. The error for an unsupported list item type gains the record option:
`expected 'Integer' or 'Text', or a record name, after 'List of'; other list item types are not supported`.
The assertion in `tests/functions_control_flow.rs` on its opening words still
holds. The error for a line that starts with no known statement lists `record`
with the other statements.

## Implementation notes

- **Syntax tree.** `Type`, `ItemType`, and `ValueType` stay small copyable enums.
  The parser gives each distinct record name an identifier at its first mention,
  and a record type holds that identifier. The checker then requires a
  declaration for every identifier.
- **Diagnostics.** The checker writes type labels, because a record's label needs
  the declaration table. The `expected` and `found` fields of `TypeMismatch`
  are owned text instead of static strings, and `UnknownRecord` is a new
  variant. Both change a public type of the library.
- **Parser.** Adds the declaration block, labelled construction, the field read
  after a name, and `set field of name to`. Existing contextual forms are tried
  first, so their meaning is kept.
- **Checker.** Collects record declarations before function signatures, because
  signatures refer to them. It resolves `length of` from the operand's type.
- **Code generation.** A record becomes a generated Rust structure whose names
  come from identifiers, not source text. The copy-avoidance rules in the
  [compiler architecture](../architecture/compiler.md#boundaries) extend to
  records: parameters borrow, and returning a local moves it. The analysis that
  decides whether a loop needs a snapshot counts a field update as an update to
  its binding. List read helpers clone the item they return, so that they accept
  records.
- **Stack frames.** The parser's `primary` and `atom`, and the checker's and
  generator's `expression`, run once per nesting level and must not grow. Put
  each new form in its own function, box large contents of new syntax-tree
  variants, and rerun the 128-level nesting tests.

No performance claim is made.

## Out of scope

Records inside records, default values, methods, comparing or ordering records,
records as dictionary keys, pipelines over records, changing an item in place
inside a list or dictionary, reading several fields at once, generic records, and
general variants (see [recoverable errors D10](recoverable-errors.md#d10-general-variants)).

## References

- Apple, *AppleScript Language Guide*, Class Reference, `record`: labelled
  properties, `product of myRecord`, and `set product of myRecord to`.
  <https://developer.apple.com/library/archive/documentation/AppleScript/Conceptual/AppleScriptLangGuide/reference/ASLR_classes.html>
- *The Swift Programming Language*, "Structures and Classes": making a structure
  with labelled values, and structures as copied values.
  <https://docs.swift.org/swift-book/documentation/the-swift-programming-language/classesandstructures/>
