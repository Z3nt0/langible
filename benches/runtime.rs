//! Compares native Langible programs with handwritten Rust. See
//! `docs/development/performance.md` for how to run it and read the results.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use langible::{compile, driver};

const WORKLOADS: [&str; 6] = [
    "startup",
    "arithmetic",
    "calls",
    "search",
    "counting",
    "pipeline",
];
const RUNS: usize = 15;
const COMPILE_RUNS: usize = 5;

type BenchResult<T> = Result<T, Box<dyn Error>>;

struct Samples(Vec<Duration>);

impl Samples {
    fn median(&self) -> Duration {
        let mut sorted = self.0.clone();
        sorted.sort();
        sorted[sorted.len() / 2]
    }

    fn summary(&self) -> String {
        self.summary_in(1000.0)
    }

    fn summary_in(&self, units_per_second: f64) -> String {
        let units = |time: Option<&Duration>| {
            time.copied().unwrap_or_default().as_secs_f64() * units_per_second
        };
        format!(
            "{:.1} ({:.1}-{:.1})",
            self.median().as_secs_f64() * units_per_second,
            units(self.0.iter().min()),
            units(self.0.iter().max())
        )
    }
}

fn compile_rust(source: &Path, output: &Path) -> BenchResult<()> {
    // Matches the driver's optimization level. Overflow checks make both programs stop on
    // overflow, which Langible always does.
    let status = Command::new("rustc")
        .args(["--edition=2024", "-C", "opt-level=2"])
        .args(["-C", "overflow-checks=on"])
        .arg(source)
        .arg("-o")
        .arg(output)
        .status()?;
    if !status.success() {
        return Err(format!("rustc failed for '{}'", source.display()).into());
    }
    Ok(())
}

fn execute(program: &Path) -> BenchResult<(Duration, Vec<u8>)> {
    let start = Instant::now();
    let output = Command::new(program).output()?;
    let elapsed = start.elapsed();
    if !output.status.success() {
        return Err(format!("'{}' failed", program.display()).into());
    }
    Ok((elapsed, output.stdout))
}

fn ratio(langible: &Samples, rust: &Samples) -> f64 {
    langible.median().as_secs_f64() / rust.median().as_secs_f64()
}

fn measure(name: &str, directory: &Path) -> BenchResult<(String, String)> {
    let workloads = Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/workloads");
    let rust_source = workloads.join(name).with_extension("rs");
    let program = compile(&fs::read_to_string(
        workloads.join(name).with_extension("ngbl"),
    )?)?;
    let executable = |label: &str, run: usize| {
        directory.join(format!(
            "{name}-{label}-{run}{}",
            std::env::consts::EXE_SUFFIX
        ))
    };

    let mut langible_builds = Samples(Vec::new());
    let mut rust_builds = Samples(Vec::new());
    for run in 0..COMPILE_RUNS {
        let start = Instant::now();
        driver::build(&program, &executable("langible", run))?;
        langible_builds.0.push(start.elapsed());
        let start = Instant::now();
        compile_rust(&rust_source, &executable("rust", run))?;
        rust_builds.0.push(start.elapsed());
    }

    let langible_program = executable("langible", 0);
    let rust_program = executable("rust", 0);
    // The first run of each program is a warm-up and checks the output.
    let (_, expected) = execute(&rust_program)?;
    let (_, actual) = execute(&langible_program)?;
    if actual != expected {
        return Err(format!("'{name}' prints different output in Langible and Rust").into());
    }
    let mut langible_runs = Samples(Vec::new());
    let mut rust_runs = Samples(Vec::new());
    for _ in 0..RUNS {
        langible_runs.0.push(execute(&langible_program)?.0);
        rust_runs.0.push(execute(&rust_program)?.0);
    }

    let row = |langible: &Samples, rust: &Samples| {
        format!(
            "| {name} | {} | {} | {:.2}x |",
            langible.summary(),
            rust.summary(),
            ratio(langible, rust)
        )
    };
    Ok((
        row(&langible_runs, &rust_runs),
        row(&langible_builds, &rust_builds),
    ))
}

fn table(title: &str, rows: &[String]) {
    println!("\n{title}\n\n| Workload | Langible | Rust | Ratio |\n| --- | --- | --- | --- |");
    for row in rows {
        println!("{row}");
    }
}

fn measure_all(directory: &Path) -> BenchResult<()> {
    let mut runtime = Vec::new();
    let mut compilation = Vec::new();
    for name in WORKLOADS {
        eprintln!("measuring {name}");
        let (runtime_row, compilation_row) = measure(name, directory)?;
        runtime.push(runtime_row);
        compilation.push(compilation_row);
    }
    table(
        &format!("Runtime in ms, median (min-max) of {RUNS} runs"),
        &runtime,
    );
    table(
        &format!("Native compilation in ms, median (min-max) of {COMPILE_RUNS} builds"),
        &compilation,
    );
    Ok(())
}

fn compile_object(source: &Path, directory: &Path) -> BenchResult<Duration> {
    let start = Instant::now();
    let output = Command::new("rustc")
        .args([
            "--edition=2024",
            "--crate-name=langible_program",
            "-C",
            "opt-level=2",
        ])
        .args(["--emit=obj", "--out-dir"])
        .arg(directory)
        .arg(source)
        .output()?;
    if !output.status.success() {
        return Err(format!("object compilation failed for '{}'", source.display()).into());
    }
    Ok(start.elapsed())
}

fn measure_compilation(source: &Path, directory: &Path) -> BenchResult<()> {
    let input = fs::read_to_string(source)?;
    let generated = directory.join("program.rs");
    let executable = directory.join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let mut frontend = Samples(Vec::new());
    let mut objects = Samples(Vec::new());
    let mut native = Samples(Vec::new());
    for run in 0..COMPILE_RUNS {
        let start = Instant::now();
        let program = compile(&input)?;
        frontend.0.push(start.elapsed());
        fs::write(&generated, program.rust_source())?;
        if run % 2 == 0 {
            objects.0.push(compile_object(&generated, directory)?);
        }
        let start = Instant::now();
        driver::build(&program, &executable)?;
        native.0.push(start.elapsed());
        fs::remove_file(&executable)?;
        if run % 2 == 1 {
            objects.0.push(compile_object(&generated, directory)?);
        }
    }
    let link = native.median().as_secs_f64() - objects.median().as_secs_f64();
    println!(
        "| {} | {} | {} | {:.1} | {} |",
        source.strip_prefix(env!("CARGO_MANIFEST_DIR"))?.display(),
        frontend.summary_in(1_000_000.0),
        objects.summary(),
        link * 1000.0,
        native.summary()
    );
    Ok(())
}

fn compile_all(directory: &Path) -> BenchResult<()> {
    println!("Median (min-max) of {COMPILE_RUNS} builds\n");
    println!("| Source | Front end (µs) | Object (ms) | Estimated link (ms) | Native build (ms) |");
    println!("| --- | --- | --- | --- | --- |");
    for folder in ["benches/workloads", "examples"] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut sources = fs::read_dir(root.join(folder))?
            .map(|entry| entry.map(|file| file.path()))
            .collect::<Result<Vec<_>, _>>()?;
        sources.sort();
        for path in sources {
            if path.extension().is_some_and(|ext| ext == "ngbl") {
                measure_compilation(&path, directory)?;
            }
        }
    }
    Ok(())
}

fn main() -> BenchResult<()> {
    let directory: PathBuf =
        std::env::temp_dir().join(format!("langible-bench-{}", std::process::id()));
    fs::create_dir(&directory)?;
    let result = if std::env::args_os().any(|arg| arg == "--compile") {
        compile_all(&directory)
    } else {
        measure_all(&directory)
    };
    let cleanup = fs::remove_dir_all(&directory);
    result?;
    Ok(cleanup?)
}
