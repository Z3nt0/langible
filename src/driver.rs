use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use crate::CompiledProgram;

static NEXT_WORKSPACE: AtomicU64 = AtomicU64::new(0);

const CLEANUP_DELAYS: [Duration; 5] = [
    Duration::from_millis(25),
    Duration::from_millis(50),
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
];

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
    match (result, remove_workspace(&directory)) {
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

fn remove_workspace(directory: &Path) -> io::Result<()> {
    remove_with_retry(directory, |path| fs::remove_dir_all(path), &CLEANUP_DELAYS)
}

fn remove_with_retry(
    path: &Path,
    mut remove: impl FnMut(&Path) -> io::Result<()>,
    delays: &[Duration],
) -> io::Result<()> {
    let mut result = remove(path);
    for delay in delays {
        match &result {
            Err(error) if is_transient_lock(error) => {
                thread::sleep(*delay);
                result = match remove(path) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                    other => other,
                };
            }
            _ => break,
        }
    }
    result
}

fn is_transient_lock(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy
    )
}

fn native_compile(program: &CompiledProgram, directory: &Path) -> Result<PathBuf, DriverError> {
    let source = directory.join("program.rs");
    fs::write(&source, program.rust_source())
        .map_err(|error| file_error("write generated source", &source, error))?;
    let executable = directory.join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let output = Command::new("rustc")
        .arg("--edition=2024")
        .arg("--crate-name=langible_program")
        .args(["-C", "opt-level=2"])
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .output()
        .map_err(DriverError::StartRustc)?;
    if !output.status.success() {
        return Err(DriverError::NativeCompilation {
            exit_code: output.status.code(),
        });
    }
    Ok(executable)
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

pub fn run(program: &CompiledProgram) -> Result<i32, DriverError> {
    run_with_args(program, &[])
}

pub fn run_with_args(
    program: &CompiledProgram,
    arguments: &[OsString],
) -> Result<i32, DriverError> {
    with_workspace(&std::env::temp_dir(), |directory| {
        let executable = native_compile(program, directory)?;
        let status = Command::new(&executable)
            .args(arguments)
            .status()
            .map_err(|error| file_error("execute program", &executable, error))?;
        Ok(status.code().unwrap_or(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Duration;

    fn denied() -> io::Error {
        io::Error::from(io::ErrorKind::PermissionDenied)
    }

    #[test]
    fn cleanup_retries_while_windows_holds_the_executable() {
        let attempts = Cell::new(0);
        let result = remove_with_retry(
            Path::new("workspace"),
            |_| {
                attempts.set(attempts.get() + 1);
                if attempts.get() < 3 {
                    Err(denied())
                } else {
                    Ok(())
                }
            },
            &[Duration::ZERO; 5],
        );
        assert!(result.is_ok());
        assert_eq!(attempts.get(), 3);
    }

    #[test]
    fn cleanup_reports_the_error_after_the_last_retry() {
        let attempts = Cell::new(0);
        let result = remove_with_retry(
            Path::new("workspace"),
            |_| {
                attempts.set(attempts.get() + 1);
                Err(denied())
            },
            &[Duration::ZERO; 5],
        );
        assert_eq!(
            result.expect_err("every attempt was denied").kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(attempts.get(), 6);
    }

    #[test]
    fn cleanup_does_not_retry_other_errors() {
        let attempts = Cell::new(0);
        let result = remove_with_retry(
            Path::new("workspace"),
            |_| {
                attempts.set(attempts.get() + 1);
                Err(io::Error::from(io::ErrorKind::InvalidInput))
            },
            &[Duration::ZERO; 5],
        );
        assert_eq!(
            result.expect_err("the error is not retried").kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(attempts.get(), 1);
    }

    #[test]
    fn cleanup_accepts_a_directory_removed_by_an_earlier_attempt() {
        let attempts = Cell::new(0);
        let result = remove_with_retry(
            Path::new("workspace"),
            |_| {
                attempts.set(attempts.get() + 1);
                if attempts.get() == 1 {
                    Err(denied())
                } else {
                    Err(io::Error::from(io::ErrorKind::NotFound))
                }
            },
            &[Duration::ZERO; 5],
        );
        assert!(result.is_ok());
    }
}
