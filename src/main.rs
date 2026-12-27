mod format_file;
mod json_diagnostics;

use std::env;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::panic;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
use std::thread;

use langible::driver::{self, DriverError};
use langible::{
    CompiledProgram, Diagnostic, FileError, FormatError, SourceFiles, compile_files, format_source,
};

const COMPILER_STACK_BYTES: usize = 16 * 1024 * 1024;

const USAGE: &str = "usage: langible check <source.ngbl> [--message-format json]\n       langible format <source.ngbl> [--check]\n       langible build <source.ngbl> [-o <output>]\n       langible run <source.ngbl> [arguments...]\n       langible --help\n       langible --version\n";

enum Command {
    Help,
    Version,
    Check(PathBuf),
    CheckJson(PathBuf),
    Format {
        source: PathBuf,
        check: bool,
    },
    Build {
        source: PathBuf,
        output: PathBuf,
    },
    Run {
        source: PathBuf,
        arguments: Vec<OsString>,
    },
}

#[derive(Debug)]
enum CliError {
    Usage,
    Extension(PathBuf),
    Read {
        path: PathBuf,
        source: io::Error,
    },
    InvalidUtf8(PathBuf),
    Write {
        path: PathBuf,
        source: io::Error,
    },
    Format(PathBuf),
    Source {
        path: PathBuf,
        diagnostic: Diagnostic,
    },
    Driver(DriverError),
    Output(io::Error),
    Thread(io::Error),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => formatter.write_str(USAGE.trim_end()),
            Self::Extension(path) => write!(
                formatter,
                "source file '{}' must use the .ngbl extension",
                path.display()
            ),
            Self::Read { path, source } => {
                write!(formatter, "could not read '{}': {source}", path.display())
            }
            Self::InvalidUtf8(path) => write!(
                formatter,
                "source file '{}' must contain valid UTF-8",
                path.display()
            ),
            Self::Write { path, source } => {
                write!(
                    formatter,
                    "could not rewrite '{}': {source}",
                    path.display()
                )
            }
            Self::Format(path) => write!(
                formatter,
                "internal formatter error for '{}'",
                path.display()
            ),
            Self::Source { path, diagnostic } => {
                let position = diagnostic.position();
                write!(
                    formatter,
                    "{}:{}:{}: error: {diagnostic}",
                    path.display(),
                    position.line,
                    position.column
                )
            }
            Self::Driver(error) => error.fmt(formatter),
            Self::Output(error) => write!(formatter, "could not write compiler output: {error}"),
            Self::Thread(error) => {
                write!(formatter, "could not start the compiler thread: {error}")
            }
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. }
            | Self::Write { source, .. }
            | Self::Output(source)
            | Self::Thread(source) => Some(source),
            Self::Source { diagnostic, .. } => Some(diagnostic),
            Self::Driver(error) => Some(error),
            Self::Usage | Self::Extension(_) | Self::InvalidUtf8(_) | Self::Format(_) => None,
        }
    }
}

fn arguments(args: Vec<OsString>) -> Result<Command, CliError> {
    match args.as_slice() {
        [command] if command == "--help" => Ok(Command::Help),
        [command] if command == "--version" => Ok(Command::Version),
        [command, source] if command == "check" => Ok(Command::Check(source.into())),
        [command, source, flag, format]
            if command == "check" && flag == "--message-format" && format == "json" =>
        {
            Ok(Command::CheckJson(source.into()))
        }
        [command, source] if command == "format" && source != "--check" => Ok(Command::Format {
            source: source.into(),
            check: false,
        }),
        [command, source, flag]
            if command == "format" && flag == "--check" && source != "--check" =>
        {
            Ok(Command::Format {
                source: source.into(),
                check: true,
            })
        }
        [command, source, arguments @ ..] if command == "run" => Ok(Command::Run {
            source: source.into(),
            arguments: arguments.to_vec(),
        }),
        [command, source] if command == "build" => {
            let source = PathBuf::from(source);
            let output = source.with_extension(env::consts::EXE_EXTENSION);
            Ok(Command::Build { source, output })
        }
        [command, source, flag, output] if command == "build" && flag == "-o" => {
            Ok(Command::Build {
                source: source.into(),
                output: output.into(),
            })
        }
        _ => Err(CliError::Usage),
    }
}

fn read_source(path: &Path) -> Result<String, CliError> {
    if path.extension() != Some(OsStr::new("ngbl")) {
        return Err(CliError::Extension(path.to_path_buf()));
    }
    fs::read_to_string(path).map_err(|source| {
        if source.kind() == io::ErrorKind::InvalidData {
            CliError::InvalidUtf8(path.to_path_buf())
        } else {
            CliError::Read {
                path: path.to_path_buf(),
                source,
            }
        }
    })
}

struct DiskFiles<'a> {
    start: &'a Path,
}

impl DiskFiles<'_> {
    fn path(&self, file: Option<&str>) -> PathBuf {
        let Some(file) = file else {
            return self.start.to_path_buf();
        };
        self.start
            .parent()
            .unwrap_or(Path::new(""))
            .join(file.replace('/', MAIN_SEPARATOR_STR))
            .components()
            .collect()
    }

    fn compile(&self, source: String) -> Result<CompiledProgram, FileError> {
        let name = self.start.file_name().unwrap_or_default().to_string_lossy();
        compile_files(&name, source, self)
    }
}

impl SourceFiles for DiskFiles<'_> {
    type Identity = PathBuf;

    fn identify(&self, file: Option<&str>) -> io::Result<PathBuf> {
        fs::canonicalize(self.path(file))
    }

    fn read(&self, file: &str) -> io::Result<String> {
        fs::read_to_string(self.path(Some(file)))
    }
}

fn read_program(path: &Path) -> Result<CompiledProgram, CliError> {
    let files = DiskFiles { start: path };
    files
        .compile(read_source(path)?)
        .map_err(|error| CliError::Source {
            path: files.path(error.file()),
            diagnostic: error.into_diagnostic(),
        })
}

fn check_json(path: &Path) -> Result<i32, CliError> {
    let files = DiskFiles { start: path };
    let (output, code) = match files.compile(read_source(path)?) {
        Ok(_) => (json_diagnostics::SUCCESS.to_owned(), 0),
        Err(error) => {
            let path = files.path(error.file());
            let output = json_diagnostics::render(&path, error.source_text(), error.diagnostic());
            (output, 1)
        }
    };
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(CliError::Output)?;
    Ok(code)
}

fn format_file(path: &Path, check: bool) -> Result<i32, CliError> {
    let source = read_source(path)?;
    let formatted = format_source(&source).map_err(|error| match error {
        FormatError::Source(diagnostic) => CliError::Source {
            path: path.to_path_buf(),
            diagnostic,
        },
        FormatError::Internal => CliError::Format(path.to_path_buf()),
    })?;
    if formatted == source {
        return Ok(0);
    }
    if check {
        writeln!(io::stdout().lock(), "{}", path.display()).map_err(CliError::Output)?;
        return Ok(1);
    }
    format_file::replace(path, &source, &formatted).map_err(|source| CliError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(0)
}

fn execute(command: Command) -> Result<i32, CliError> {
    match command {
        Command::Help => io::stdout()
            .lock()
            .write_all(USAGE.as_bytes())
            .map_err(CliError::Output)?,
        Command::Version => writeln!(
            io::stdout().lock(),
            "langible {}",
            env!("CARGO_PKG_VERSION")
        )
        .map_err(CliError::Output)?,
        Command::Check(path) => {
            read_program(&path)?;
        }
        Command::CheckJson(path) => return check_json(&path),
        Command::Format { source, check } => return format_file(&source, check),
        Command::Build { source, output } => {
            driver::build(&read_program(&source)?, &output).map_err(CliError::Driver)?
        }
        Command::Run { source, arguments } => {
            return driver::run(&read_program(&source)?, &arguments).map_err(CliError::Driver);
        }
    }
    Ok(0)
}

fn main() {
    let args = env::args_os().skip(1).collect();
    let result = thread::Builder::new()
        .name(String::from("langible"))
        .stack_size(COMPILER_STACK_BYTES)
        .spawn(move || arguments(args).and_then(execute))
        .map_err(CliError::Thread)
        .and_then(|handle| {
            handle
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload))
        });
    let code = match result {
        Ok(code) => code,
        Err(error) => {
            let code = if matches!(error, CliError::Usage) {
                2
            } else {
                1
            };
            if writeln!(io::stderr().lock(), "{error}").is_err() {
                std::process::exit(code);
            }
            code
        }
    };
    std::process::exit(code);
}
