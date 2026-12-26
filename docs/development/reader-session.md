# Reader session

This guide runs the Months 1–2 [roadmap](../roadmap.md) check: a representative
reader works with the [score report](../specs/score-report.md), and answers short
reading questions about wording that the
[plain wording contract](../specs/plain-wording.md) changed or kept.

Readability claims stay hypotheses until sessions like this one support them.

## Who to invite

Invite someone who keeps lists or tables, such as a class roster or a household
budget in a spreadsheet, and who has not written programs. Run one reader at a
time. Three to five readers give a first signal. One reader is enough to find
wording that blocks someone completely.

## Before the session

- Install the [developer preview](developer-preview.md) on the machine the reader
  will use, and check that the score report runs.
- Print or open this page's tasks and questions, without the notes for the
  facilitator.
- Ask for consent to take notes. Record no names. Number readers R1, R2, and so
  on.

## Ground rules for the facilitator

- Do not explain syntax, keywords, or errors. If the reader asks what something
  means, ask what they think it means and note the answer.
- Ask the reader to think aloud. Note where they pause, reread, or guess.
- Allow about 45 minutes. Stop any task after 5 minutes without progress, and
  record it as not completed.

## Tasks

### 1. Read the report

Show `examples/score-report.ngbl`. Ask: "What will this print?" Do not run it
yet. Record the prediction, then run it and record whether it matched.

### 2. Change the cutoff

Ask the reader to make the report list only students with 85 or more, then run
it. The expected change is `Let passing_score be 85.`, which prints only Ben.

### 3. Add a student

Ask the reader to add Eve with a score of 88 and run the report again. The
expected result lists Ben and Eve, and a total of 2.

### 4. Fix a mistake

Change Cai's score to `"84"`, with quotes, and run `langible check`. Show the
reader the error. Ask what is wrong and how to fix it. Record the words they use
for the problem.

## Reading questions

Show each snippet on its own. Ask the question, record the answer in the
reader's words, and ask how sure they are on a scale from 1 (guessing) to 5
(certain).

| # | Snippet | Question | Correct answer |
| --- | --- | --- | --- |
| Q1 | `if place is "Mill"` then `show "found"` | When is `found` shown? | When `place` is the text `Mill` |
| Q2 | `if place is not "Mill"` then `show "other"` | When is `other` shown? | When `place` is anything except `Mill` |
| Q3 | `repeat 3 times` then `show "hello"` then `end repeat` | What is shown? | `hello` three times |
| Q4 | `var count = 3`, then `while count > 0`, `set count to count - 5`, `show "still going"`, `end while` | How many times is `still going` shown? | Once. The condition is checked only before each round |
| Q5 | `from score in [72, 91, 84]`, `sort ascending`, `end` | What order are the scores in? | `[72, 84, 91]` |
| Q6 | `var queue = [1, 2]`, then `set queue to queue adding 4` | What is in `queue` now? | `[1, 2, 4]` |
| Q7 | `set queue to queue removing first item` after Q6 | What is in `queue` now? | `[2, 4]` |
| Q8 | `lookup "Zed" in scores otherwise 0` with no Zed in `scores` | What is the result? | `0` |
| Q9 | `item at position 1 in [72, 91]` | What is the result? | `72` |

## What the answers decide

- Q1 and Q2 check `is` and `is not`. Q3 checks `repeat N times`. If two or more
  readers in five misread one of them, reopen that part of the plain wording
  contract.
- Q4 checks the watcher reading of `while`, under decision D5. An answer of
  zero, or "it stops as soon as count is below zero", is the watcher reading. If
  two or more readers in five give it, draft a contract to rename `while`.
- Q5 checks `sort ascending`, under D6. Q6 and Q7 check list update order, under
  D8. Q8 and Q9 check lookup fallbacks and one-based positions.
- Task 4 feeds the error message contract deferred by D7. Note whether the
  reader understood "expected" and "found", and which words they used instead.

## Results

Add each session below as a dated entry, with reader numbers, task outcomes,
each answer and confidence, and anything the reader said about the wording.
Results that change a decision go into a new contract, not into this page.

No sessions have been run yet.
