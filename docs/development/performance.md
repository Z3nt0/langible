# Performance baseline

This compares native Langible programs with handwritten Rust on the same work.
In the recorded run, Langible kept up on plain arithmetic and came close on list
searches. Function calls took about twice as long, list pipelines over four times
as long, and dictionary updates over eleven times as long.

## Run it

```sh
cargo bench --locked --offline --bench runtime
```

This takes about two minutes. Close other heavy programs first. The benchmark
stops if a Langible program and its Rust version print different output.

## Runtime

Median milliseconds over 15 runs, with the fastest and slowest in parentheses.
A ratio above 1 means Langible was slower.

| Workload | What it does | Langible | Rust | Ratio |
| --- | --- | --- | --- | --- |
| startup | Print one word | 20.7 (19.7-25.0) | 20.3 (19.2-28.8) | 1.02x |
| arithmetic | Longest Collatz chain from 1 to 1,000,000 | 255.7 (251.7-315.2) | 318.3 (307.8-333.5) | 0.80x |
| calls | Recursive Fibonacci of 40 | 781.4 (761.5-1599.4) | 369.2 (357.7-857.6) | 2.12x |
| search | 5,000,000 binary searches of 1,000 integers | 276.0 (267.6-285.4) | 202.3 (199.3-228.8) | 1.36x |
| pipeline | 200,000 passes that filter, add to, and sum 1,000 integers | 785.4 (685.0-1090.0) | 178.5 (161.5-239.3) | 4.40x |
| counting | 1,000,000 dictionary updates across 1,000 keys | 382.3 (378.9-393.4) | 33.4 (32.1-38.0) | 11.45x |

Every time includes starting the process, about 20 ms here. That hides part of
the gap when the Rust program is short. Without startup, counting is closer to 28
times slower. An earlier run on the same machine gave ratios within about 5% of
these.

## Effect of removing copies

The first baseline, at commit `2f9f6a5`, copied a list or dictionary for every
function call, dictionary update, and loop. The compiler now avoids those copies
where a program cannot tell the difference. The
[compiler architecture](../architecture/compiler.md#boundaries) has the rules.

| Workload | Langible before | Langible after | Ratio before | Ratio after |
| --- | --- | --- | --- | --- |
| search | 974.0 | 276.0 | 4.70x | 1.36x |
| counting | 682.2 | 382.3 | 21.25x | 11.45x |
| pipeline | 745.8 | 785.4 | 4.55x | 4.40x |

Search and counting improved well beyond the variation between runs. The pipeline
did not change measurably. It avoids one copy per loop, but building a new list at
each stage costs more.

## Where the time goes

Each cost was tested on the first baseline by editing the generated Rust to
remove it and timing it again. Those were one-off experiments and are not
part of the benchmark. Their times come from a separate session, so compare them
only with each other.

- **Counting used to scan the dictionary for each key.** With the copies removed,
  it took 411 ms, mostly spent scanning. The Rust version used a hash map and took
  36 ms. Langible now indexes keys with a hash map and keeps entries in insertion
  order for iteration and display.
- **The pipeline builds a new list for each filter and transformation.** Reserving
  space up front, along with removing copies, cut the time from 733 ms to 567 ms.
  Rust took 262 ms in a single pass. Langible now reserves space based on each
  stage's input length and still runs the stages separately.
- **Calls check the recursion limit and return a possible error.** Removing the
  limit check cut the time from 777 ms to 681 ms. Rust took 387 ms.
- **Arithmetic pays for overflow checks in both languages.** Rust dropped from
  332 ms to 122 ms with its checks turned off. Why Langible beats checked Rust
  here has not been investigated.

## Native compilation

Median milliseconds over five builds, including `rustc` and linking. The Langible
column leaves out parsing and checking the `.ngbl` source, which was not timed.

| Workload | Langible | Rust | Ratio |
| --- | --- | --- | --- |
| startup | 321.7 (303.8-408.8) | 228.5 (215.6-289.9) | 1.41x |
| arithmetic | 400.1 (350.8-419.8) | 280.8 (232.4-302.9) | 1.42x |
| calls | 342.6 (333.6-371.1) | 228.6 (220.3-331.0) | 1.50x |
| search | 1533.4 (1148.4-2172.7) | 400.9 (326.5-501.6) | 3.82x |
| pipeline | 930.6 (851.9-1013.4) | 263.0 (239.6-459.6) | 3.54x |
| counting | 373.5 (364.2-418.3) | 324.5 (323.7-330.4) | 1.15x |

Compilation times vary more between runs than runtimes do. Search took 861 ms in
the run before this one.

Search and pipeline, the slowest to compile, each contain a list of 1,000 numbers.

### Compile-time levers

Run `cargo bench --locked --offline --bench runtime -- --compile` to measure
all workloads and examples. See the [measurement notes](testing.md#performance)
for the limits of the link estimate.

These changes were kept. The [compiler architecture](../architecture/compiler.md)
has their rules.

- **Constant lists are copied from a slice.** This halved the processor time that
  `rustc` and the linker spend on the two programs with 1,000-item lists. Lists
  with computed items keep their original evaluation order.
- **Programs contain only the runtime helpers they use.** Object generation used
  25% less processor time for startup and 7% less for counting.
- **Windows GNU builds link with the bundled LLD.** Startup and calls each built in
  17% less time. This does not affect MSVC builds.
- **`run` reuses an unchanged executable.** A repeated run of the functions example
  used about 85% less processor time than compiling it again. The first run of a
  program uses slightly more, because it also asks for the `rustc` version and
  copies the executable.

These settings were tried and rejected:

| Setting | Result |
| --- | --- |
| `opt-level=1` | Some builds were faster, but arithmetic and search ran about 43% slower and calls about 30% slower |
| `codegen-units=1` | Used less processor time, but counting took 24% longer to build because less work ran in parallel |
| `debuginfo=0` | No repeatable change; this is already the default |
| `strip=debuginfo`, `strip=symbols` | No repeatable change in time; executables shrank from about 4.9 MB to 1.2 MB and 0.9 MB |
| `--cap-lints=allow` | No repeatable change |
| `link-arg=-fuse-ld=lld` | The bundled GCC still used GNU `ld` |

These results come from interleaved builds on a busy Windows GNU machine with an
AMD Ryzen 5 5600H and Rust 1.100.1. They are not comparable with the tables above.
MSVC builds were not measured.

## How the comparison works

- Programs are in [`benches/workloads`](../../benches/workloads), one `.ngbl` and
  one `.rs` file per workload. The runner is
  [`benches/runtime.rs`](../../benches/runtime.rs).
- The Rust versions do the same task the way a Rust programmer normally would.
  They borrow lists, chain iterators, and use a hash map.
- Both sides use Rust 2024 and `opt-level=2`, the setting `langible build` uses.
  Rust also gets `overflow-checks=on`, because Langible always stops on overflow.
- Each program gets one untimed warm-up run. Timed runs then alternate between the
  two languages.

Recorded on 2026-12-16 on Windows 11 x64 with an Intel Core i7-10700, 32 GB of
memory, the Balanced power plan, and Rust 1.96.0 (MSVC). These results describe
these six programs on one machine. Other platforms have not been measured.
