use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

const WRAPPER: &str = r#"
use std::io::Write;
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let real = std::env::var_os("TEST_REAL_RUSTC").expect("the real rustc is set");
    if std::env::var_os("TEST_REJECT_LLD").is_some() && args.iter().any(|arg| arg == "linker=rust-lld") {
        std::process::exit(1);
    }
    let status = std::process::Command::new(real).args(&args).status().expect("rustc starts");
    if args.iter().any(|arg| arg == "-vV") {
        if let Some(suffix) = std::env::var_os("TEST_VERSION_SUFFIX") {
            println!("{}", suffix.display());
        }
    } else {
        let log = std::env::var_os("TEST_COMPILE_LOG").expect("the log is set");
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log).expect("the log opens");
        log.write_all(b"x").expect("the log is writable");
    }
    std::process::exit(status.code().unwrap_or(1));
}
"#;

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
static TOOLS: OnceLock<Tools> = OnceLock::new();

struct Tools {
    wrapper: Vec<u8>,
    real_rustc: PathBuf,
}

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "langible-run-cache-test-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("tools")).expect("a test directory can be created");
        let workspace = Self(path);
        let tools = TOOLS.get_or_init(|| build_tools(&workspace.0));
        let wrapper = workspace.wrapper();
        if !wrapper.exists() {
            fs::write(wrapper, &tools.wrapper).expect("the wrapper can be written");
        }
        make_executable(&workspace.wrapper());
        workspace
    }

    fn wrapper(&self) -> PathBuf {
        self.0
            .join("tools")
            .join(format!("rustc{}", std::env::consts::EXE_SUFFIX))
    }

    fn cache(&self) -> PathBuf {
        self.0.join("cache")
    }

    fn write(&self, text: &str) {
        fs::write(self.0.join("program.ngbl"), text).expect("the program can be written");
    }

    fn command(&self) -> Command {
        let tools = TOOLS.get().expect("the workspace built the tools");
        let mut command = Command::new(env!("CARGO_BIN_EXE_langible"));
        command
            .arg("run")
            .arg(self.0.join("program.ngbl"))
            .env("PATH", self.search_path())
            .env("TEST_REAL_RUSTC", &tools.real_rustc)
            .env("TEST_COMPILE_LOG", self.0.join("compiles"))
            .env("LANGIBLE_CACHE_DIR", self.cache())
            .env_remove("LANGIBLE_NO_CACHE");
        command
    }

    fn search_path(&self) -> std::ffi::OsString {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let directories =
            std::iter::once(self.0.join("tools")).chain(std::env::split_paths(&inherited));
        std::env::join_paths(directories).expect("the search path can be joined")
    }

    fn run(&self) -> Output {
        self.command().output().expect("the compiler starts")
    }

    fn compilations(&self) -> usize {
        fs::read(self.0.join("compiles")).map_or(0, |log| log.len())
    }

    fn entry(&self) -> PathBuf {
        let entries: Vec<_> = fs::read_dir(self.cache())
            .expect("the cache is readable")
            .map(|entry| entry.expect("the entry is readable").path())
            .collect();
        assert_eq!(entries.len(), 1, "{entries:?}");
        entries[0].clone()
    }

    fn cached_executable(&self) -> PathBuf {
        self.entry()
            .join(format!("program{}", std::env::consts::EXE_SUFFIX))
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("the test directory can be removed");
    }
}

fn build_tools(directory: &Path) -> Tools {
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .expect("rustc starts");
    let sysroot = String::from_utf8(output.stdout).expect("the sysroot is UTF-8");
    let suffix = std::env::consts::EXE_SUFFIX;
    let real_rustc = Path::new(sysroot.trim()).join(format!("bin/rustc{suffix}"));
    let source = directory.join("wrapper.rs");
    let executable = directory.join(format!("wrapper{suffix}"));
    fs::write(&source, WRAPPER).expect("the wrapper source can be written");
    let status = Command::new(&real_rustc)
        .arg("--edition=2024")
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .status()
        .expect("rustc starts");
    assert!(status.success());
    Tools {
        wrapper: fs::read(&executable).expect("the wrapper is readable"),
        real_rustc,
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .expect("the wrapper can be made executable");
}

#[cfg(not(unix))]
fn make_executable(_: &Path) {}

fn assert_output(output: &Output, status: i32, stdout: &str, stderr: &str) {
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr);
    assert_eq!(String::from_utf8_lossy(&output.stdout), stdout);
    assert_eq!(output.status.code(), Some(status));
}

#[test]
fn a_repeated_run_reuses_the_executable_with_the_same_result() {
    let workspace = Workspace::new();
    workspace.write("show \"before\"\nshow quotient(1, 0)\n");
    for _ in 0..3 {
        assert_output(
            &workspace.run(),
            1,
            "before\n",
            "runtime error at 2:6: division by zero\n",
        );
    }
    assert_eq!(workspace.compilations(), 1);
}

#[test]
fn a_changed_program_is_compiled_again() {
    let workspace = Workspace::new();
    for (text, expected, compilations) in [
        ("show 1", "1\n", 1),
        ("show 2", "2\n", 2),
        ("show 1", "1\n", 2),
    ] {
        workspace.write(text);
        assert_output(&workspace.run(), 0, expected, "");
        assert_eq!(workspace.compilations(), compilations);
    }
}

#[test]
fn one_cached_executable_receives_the_arguments_of_each_run() {
    let workspace = Workspace::new();
    workspace.write(
        "read name from argument 1 as Text\nread count from argument 2 as Integer\nshow name\nshow count + 1\n",
    );
    let cases: [(&[&str], i32, &str, &str); 4] = [
        (&["Ana", "1"], 0, "Ana\n2\n", ""),
        (&["two words", "-5"], 0, "two words\n-4\n", ""),
        (
            &["Ana"],
            1,
            "",
            "runtime error at 2:1: argument 2 for 'count' is missing; this program needs 2 arguments, but was given 1\n",
        ),
        (&["--check", "41"], 0, "--check\n42\n", ""),
    ];
    for (arguments, status, stdout, stderr) in cases {
        let output = workspace
            .command()
            .args(arguments)
            .output()
            .expect("the compiler starts");
        assert_output(&output, status, stdout, stderr);
        assert_eq!(workspace.compilations(), 1);
        assert!(workspace.cached_executable().is_file());
    }
}

#[test]
fn another_rustc_version_is_never_served_an_old_executable() {
    let workspace = Workspace::new();
    workspace.write("show 1");
    assert_output(&workspace.run(), 0, "1\n", "");
    for _ in 0..2 {
        let output = workspace
            .command()
            .env("TEST_VERSION_SUFFIX", "another version")
            .output()
            .expect("the compiler starts");
        assert_output(&output, 0, "1\n", "");
        assert_eq!(workspace.compilations(), 2);
    }
}

#[test]
fn damaged_entries_are_rebuilt() {
    let workspace = Workspace::new();
    workspace.write("show \"intact\"");
    assert_output(&workspace.run(), 0, "intact\n", "");
    let damages: [fn(&Workspace); 4] = [
        |workspace| {
            fs::write(workspace.cached_executable(), b"not a program").expect("it is writable");
        },
        |workspace| {
            fs::remove_file(workspace.cached_executable()).expect("it is removable");
        },
        |workspace| {
            fs::write(workspace.entry().join("record"), b"").expect("it is writable");
        },
        |workspace| {
            fs::remove_file(workspace.entry().join("record")).expect("it is removable");
        },
    ];
    for (index, damage) in damages.iter().enumerate() {
        damage(&workspace);
        for _ in 0..2 {
            assert_output(&workspace.run(), 0, "intact\n", "");
            assert_eq!(workspace.compilations(), index + 2);
        }
    }
}

#[test]
fn opting_out_compiles_every_time_and_stores_nothing() {
    let workspace = Workspace::new();
    workspace.write("show 1");
    for compilations in 1..=2 {
        let output = workspace
            .command()
            .env("LANGIBLE_NO_CACHE", "1")
            .output()
            .expect("the compiler starts");
        assert_output(&output, 0, "1\n", "");
        assert_eq!(workspace.compilations(), compilations);
    }
    assert!(!workspace.cache().exists());
}

#[test]
fn a_run_succeeds_when_the_bundled_linker_does_not_work() {
    let workspace = Workspace::new();
    workspace.write("show 1");
    let output = workspace
        .command()
        .env("TEST_REJECT_LLD", "1")
        .output()
        .expect("the compiler starts");
    assert_output(&output, 0, "1\n", "");
    assert_eq!(workspace.compilations(), 1);
}

#[test]
fn an_unusable_cache_directory_does_not_stop_a_run() {
    let workspace = Workspace::new();
    workspace.write("show 1");
    fs::write(workspace.cache(), "a file").expect("the obstacle can be written");
    assert_output(&workspace.run(), 0, "1\n", "");
    assert_eq!(
        fs::read(workspace.cache()).expect("the obstacle is readable"),
        b"a file"
    );
}

#[test]
fn simultaneous_runs_share_one_complete_entry() {
    let workspace = Workspace::new();
    workspace.write("show \"shared\"");
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| assert_output(&workspace.run(), 0, "shared\n", ""));
        }
    });
    let compilations = workspace.compilations();
    assert_output(&workspace.run(), 0, "shared\n", "");
    assert_eq!(workspace.compilations(), compilations);
    assert!(workspace.cached_executable().is_file());
}
