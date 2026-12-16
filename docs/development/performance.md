# Performance baseline

This compares native Langible programs with handwritten Rust on the same work.
In the recorded run, Langible kept up on plain arithmetic. It took about twice as
long on function calls, about five times as long on lists, and over twenty times
as long on dictionary updates.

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
| startup | Print one word | 20.8 (19.5-22.7) | 20.9 (19.4-23.8) | 0.99x |
| arithmetic | Longest Collatz chain from 1 to 1,000,000 | 252.1 (249.4-255.8) | 308.6 (306.2-310.2) | 0.82x |
| calls | Recursive Fibonacci of 40 | 759.7 (756.5-827.2) | 353.8 (351.7-371.1) | 2.15x |
| search | 5,000,000 binary searches of 1,000 integers | 974.0 (937.6-1154.1) | 207.4 (198.6-241.2) | 4.70x |
| pipeline | 200,000 passes that filter, add to, and sum 1,000 integers | 745.8 (732.4-1015.5) | 164.0 (161.7-194.0) | 4.55x |
| counting | 1,000,000 dictionary updates across 1,000 keys | 682.2 (648.0-768.4) | 32.1 (31.3-34.2) | 21.25x |

Every time includes starting the process, about 21 ms here. That hides part of
the gap when the Rust program is short. Without startup, counting is roughly 50
to 60 times slower. An earlier run on the same machine gave ratios within about
6% of these.

## Where the time goes

Each cause was tested by editing the generated Rust to remove one cost and timing
it again. These were one-off experiments and are not part of the benchmark. Their
times come from a separate session, so compare them only with each other.

- **Search copies the whole list on every call.** Borrowing the list instead cut
  the time from 1,038 ms to 289 ms. Rust took 200 ms.
- **Counting copies the whole dictionary on every update and scans it for each
  key.** Updating in place cut the time from 701 ms to 411 ms. Most of what
  remains is the scan. The Rust version uses a hash map and took 36 ms.
- **The pipeline builds a new list at each stage.** Reserving space for those
  lists up front, along with removing copies, cut the time from 733 ms to 567 ms.
  Removing the copies alone did not help. Rust took 262 ms in a single pass.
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
| startup | 320.9 (298.5-429.1) | 229.9 (218.7-313.5) | 1.40x |
| arithmetic | 328.9 (327.5-332.3) | 218.1 (216.8-229.0) | 1.51x |
| calls | 401.3 (331.4-578.6) | 234.4 (220.8-277.4) | 1.71x |
| search | 859.1 (850.1-904.7) | 240.1 (236.4-414.7) | 3.58x |
| pipeline | 898.9 (881.8-940.4) | 244.4 (232.8-494.1) | 3.68x |
| counting | 432.4 (411.8-560.7) | 397.8 (322.8-485.6) | 1.09x |

Search and pipeline, the slowest to compile, each contain a list of 1,000 numbers.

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
