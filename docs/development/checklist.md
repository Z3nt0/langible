# Langible project checklist

The [roadmap](../roadmap.md) explains the milestone order. Mark an item complete
when its result is available in the project docs or verification record.

## Compiler and pilot materials

- [x] Implement the [sentence pipeline](../specs/numbers-and-collections.md#sentence-syntax)
  alongside the existing collection expression.
- [x] Run the [exact example](../../examples/sentence-pipeline.ngbl) through
  `check` and `run`. Confirm it prints `[96, 89]`.
- [x] Publish the [participant handout](readability-test.md) and
  [facilitator key](testing.md#facilitator-key).

## Next milestone

- [ ] Ask three first-time readers to complete the handout individually.
- [ ] Record first-attempt output predictions, cutoff edits, and any wording
  that made readers pause.
- [ ] Summarize recurring issues and record the decision on wording,
  documentation, or diagnostics.

## First application and developer preview

- [ ] Choose the first application and record its reader, input, expected
  output, and a realistic edit.
- [ ] Agree on a language contract and acceptance cases for any new compiler
  behavior the application needs.
- [ ] Add the runnable application example and verify its documented output
  and a representative failure case.
- [ ] Follow [local setup](setup.md) from a fresh Windows x64 checkout and run
  the [configured checks](commands.md).
- [ ] Document the preview distribution method and verified platform.

## Performance and platforms

- [ ] Record a reproducible comparison with equivalent Rust on a representative
  workload.
- [ ] Choose any additional platform based on demand, then verify native build
  and execution before documenting support.
