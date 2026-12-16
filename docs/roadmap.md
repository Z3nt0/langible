# Langible roadmap

Langible aims to make programs easier for nontechnical readers and AI-assisted
programmers to understand and edit. The current compiler checks, builds, and
runs `.ngbl` programs on Windows x64. It supports both collection pipeline
forms, typed functions, control flow, and ordered dictionaries.

This is a proposed milestone order. Use the [project checklist](development/checklist.md)
to track the work.

## 1. Evaluate the sentence syntax

Start with the [two-minute reader pilot](development/readability-test.md). Record
whether readers can predict the output and change the cutoff correctly on the
first attempt. Pay attention to how they interpret `Keep`, `Add`, and `Save as`.
Use the observations to decide whether to keep the wording, clarify the example
or diagnostics, or draft a syntax revision.

## 2. Choose the first application

Pick one task a target reader would want to run and edit. A score or attendance
report is a candidate because the current compiler can store scores by name,
filter scores, and display summaries. Agree on the intended user, a sample
input, the expected output, and one realistic edit. If the task exposes a
compiler gap, agree on its language contract and acceptance cases before
implementation.

## 3. Prepare a developer preview

Use the first application to verify the path from a fresh checkout to a working
native program on Windows x64. Run the [configured checks](development/commands.md),
exercise both the successful path and a common error, and document the chosen
distribution method and verified platform.

## 4. Measure performance and assess platform support

Once a representative application exists, compare its native runtime with an
equivalent Rust program using the same inputs and observable behavior. Report
program compilation time separately from runtime if measuring both. Evaluate
additional platforms with the native build and execution tests before listing
them as supported.
