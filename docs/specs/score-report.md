# Score report

Langible's first application is a score report for someone maintaining a small
class roster. The [source file](../../examples/score-report.ngbl) holds student
names, integer scores, and a single editable cutoff.

## Run the report

```sh
cargo run --locked --offline -- run examples/score-report.ngbl
```

The report includes every student whose score meets or exceeds the cutoff,
in roster order. It prints the cutoff, the qualifying names and scores, and
the total number of students who qualified.

## Sample output

The sample roster has Ana at 72, Ben at 91, Cai at 84, and Dee at 80. The
following output uses a cutoff of 80.

```text
Passing score
80
Qualifying scores
{"Ben" to 91, "Cai" to 84, "Dee" to 80}
Total qualified
3
```

Change `Let passing_score be 80.` to `Let passing_score be 85.` and run it
again. Ben is the only qualifying student, so the total is 1. A cutoff of 92
produces an empty dictionary and a total of 0. A score entered as text, such
as `"84"`, produces a type error during `check`.
