# Langible roadmap

Langible aims to make programs easier for nontechnical readers and AI-assisted
programmers to understand and edit. The current compiler checks, builds, and
runs `.ngbl` programs on Windows x64. It supports both collection pipeline
forms, typed functions, control flow, and ordered dictionaries.

This is a proposed milestone order. The [capability checklist](development/checklist.md)
tracks what the language can express and lists candidates for future work.

## 1. Choose the first application

Pick one task a target reader would want to run and edit. A score or attendance
report is a candidate because the current compiler can store scores by name,
filter scores, and display summaries. Agree on the intended user, a sample
input, the expected output, and one realistic edit. If the task exposes a
compiler gap, agree on its language contract and acceptance cases before
implementation.

## 2. Prepare a developer preview

Use the first application to verify the path from a fresh checkout to a working
native program on Windows x64. Run the [configured checks](development/commands.md),
exercise both the successful path and a common error, and document the chosen
distribution method and verified platform.

## 3. Measure performance and assess platform support

Once a representative application exists, compare its native runtime with an
equivalent Rust program using the same inputs and observable behavior. Report
program compilation time separately from runtime if measuring both. Evaluate
additional platforms with the native build and execution tests before listing
them as supported.
