use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::CompiledProgram;
use crate::cache;
use crate::cleanup::remove_directory;

const RUSTC_FLAGS: [&str; 4] = [
    "--edition=2024",
    "--crate-name=langible_program",
    "-C",
    "opt-level=2",
];

#[cfg(all(target_arch = "x86_64", windows, target_env = "gnu"))]
const LINKER_FLAGS: &[&str] = &[
    "-C",
    "linker=rust-lld",
    "-C",
    "linker-flavor=ld.lld",
    "-C",
    "link-arg=--stack=2097152",
];
#[cfg(not(all(target_arch = "x86_64", windows, target_env = "gnu")))]
const LINKER_FLAGS: &[&str] = &[];

static NEXT_WORKSPACE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum DriverError {
    Io {
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    StartRustc(io::Error),
    NativeCompilation {
        exit_code: Option<i32>,
    },
    OutputExists(PathBuf),
    Cleanup {
        path: PathBuf,
        source: io::Error,
        previous: Option<Box<DriverError>>,
    },
}

impl fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                action,
                path,
                source,
            } => write!(
                formatter,
                "could not {action} '{}': {source}",
                path.display()
            ),
            Self::StartRustc(source) => write!(
                formatter,
                "could not start rustc: {source}; install Rust and make rustc available on PATH"
            ),
            Self::NativeCompilation { exit_code } => {
                write!(formatter, "native compilation failed")?;
                if let Some(code) = exit_code {
                    write!(formatter, " with exit code {code}")?;
                }
                formatter.write_str("; verify Rust and the native linker installation")
            }
            Self::OutputExists(path) => write!(
                formatter,
                "output '{}' already exists; choose another output path",
                path.display()
            ),
            Self::Cleanup {
                path,
                source,
                previous,
            } => {
                if let Some(previous) = previous {
                    write!(formatter, "{previous}; ")?;
                }
                write!(
                    formatter,
                    "could not clean temporary directory '{}': {source}",
                    path.display()
                )
            }
        }
    }
}

impl Error for DriverError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::StartRustc(source) | Self::Cleanup { source, .. } => {
                Some(source)
            }
            Self::NativeCompilation { .. } | Self::OutputExists(_) => None,
        }
    }
}

fn file_error(action: &'static str, path: &Path, source: io::Error) -> DriverError {
    DriverError::Io {
        action,
        path: path.to_path_buf(),
        source,
    }
}

fn with_workspace<T>(
    parent: &Path,
    action: impl FnOnce(&Path) -> Result<T, DriverError>,
) -> Result<T, DriverError> {
    let absolute_parent = if parent.is_absolute() {
        parent.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| file_error("access working directory", parent, error))?
            .join(parent)
    };
    let mut created = None;
    for _ in 0..100 {
        let directory = absolute_parent.join(format!(
            ".langible-build-{}-{}",
            std::process::id(),
            NEXT_WORKSPACE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&directory) {
            Ok(()) => {
                created = Some(directory);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(file_error("create staging directory", &directory, error)),
        }
    }
    let directory = created.ok_or_else(|| {
        file_error(
            "create staging directory",
            &absolute_parent,
            io::Error::new(io::ErrorKind::AlreadyExists, "no available staging name"),
        )
    })?;
    let result = action(&directory);
    match (result, remove_directory(&directory)) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (result, Err(source)) => {
            let previous = match result {
                Ok(_) => None,
                Err(error) => Some(Box::new(error)),
            };
            Err(DriverError::Cleanup {
                path: directory,
                source,
                previous,
            })
        }
    }
}

fn native_compile(program: &CompiledProgram, directory: &Path) -> Result<PathBuf, DriverError> {
    let source = directory.join("program.rs");
    fs::write(&source, program.rust_source())
        .map_err(|error| file_error("write generated source", &source, error))?;
    let executable = directory.join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let mut status = invoke_rustc(&source, &executable, LINKER_FLAGS)?;
    if !status.success() && !LINKER_FLAGS.is_empty() {
        status = invoke_rustc(&source, &executable, &[])?;
    }
    if !status.success() {
        return Err(DriverError::NativeCompilation {
            exit_code: status.code(),
        });
    }
    Ok(executable)
}

fn invoke_rustc(
    source: &Path,
    executable: &Path,
    linker_flags: &[&str],
) -> Result<ExitStatus, DriverError> {
    let output = Command::new("rustc")
        .args(RUSTC_FLAGS)
        .args(linker_flags)
        .arg(source)
        .arg("-o")
        .arg(executable)
        .output()
        .map_err(DriverError::StartRustc)?;
    Ok(output.status)
}

pub fn build(program: &CompiledProgram, output: &Path) -> Result<(), DriverError> {
    if output.exists() {
        return Err(DriverError::OutputExists(output.to_path_buf()));
    }
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    with_workspace(parent, |directory| {
        let executable = native_compile(program, directory)?;
        fs::hard_link(&executable, output).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                DriverError::OutputExists(output.to_path_buf())
            } else {
                file_error("publish executable", output, error)
            }
        })
    })
}

pub fn run(program: &CompiledProgram, arguments: &[OsString]) -> Result<i32, DriverError> {
    let flags = [&RUSTC_FLAGS, LINKER_FLAGS].concat();
    let Some(entry) = cache::Entry::locate(&flags, program.rust_source()) else {
        return compile_and_run(program, arguments, |_| {});
    };
    let query = start_version_query();
    if !entry.exists() {
        return compile_and_run(program, arguments, |executable| {
            if let Some(version) = rustc_version(query) {
                entry.store(&version, executable);
            }
        });
    }
    let Some(version) = rustc_version(query) else {
        return compile_and_run(program, arguments, |_| {});
    };
    if let Some(executable) = entry.executable(&version)
        && let Ok(code) = execute(&executable, arguments)
    {
        return Ok(code);
    }
    compile_and_run(program, arguments, |executable| {
        entry.store(&version, executable);
    })
}

fn compile_and_run(
    program: &CompiledProgram,
    arguments: &[OsString],
    compiled: impl FnOnce(&Path),
) -> Result<i32, DriverError> {
    with_workspace(&std::env::temp_dir(), |directory| {
        let executable = native_compile(program, directory)?;
        compiled(&executable);
        execute(&executable, arguments)
    })
}

fn execute(executable: &Path, arguments: &[OsString]) -> Result<i32, DriverError> {
    let status = Command::new(executable)
        .args(arguments)
        .status()
        .map_err(|error| file_error("execute program", executable, error))?;
    Ok(status.code().unwrap_or(1))
}

fn start_version_query() -> io::Result<Child> {
    Command::new("rustc")
        .arg("-vV")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

fn rustc_version(query: io::Result<Child>) -> Option<String> {
    let output = query.and_then(Child::wait_with_output).ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8(output.stdout).ok())?
}
