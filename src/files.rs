use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::hash::Hash;
use std::io;
use std::rc::Rc;

use crate::Diagnostic;
use crate::ast::{FileId, Module, Name, RecordId, START_FILE, Statement};
use crate::lexer;
use crate::parser::Parser;
use crate::validate::{self, ValidatedProgram};

pub trait SourceFiles {
    type Identity: Eq + Hash;

    fn identify(&self, file: Option<&str>) -> io::Result<Self::Identity>;

    fn read(&self, file: &str) -> io::Result<String>;
}

#[derive(Debug)]
pub struct FileError {
    file: Option<String>,
    source_text: String,
    diagnostic: Diagnostic,
}

impl FileError {
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    pub fn source_text(&self) -> &str {
        &self.source_text
    }

    pub fn diagnostic(&self) -> &Diagnostic {
        &self.diagnostic
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        self.diagnostic
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.diagnostic.fmt(formatter)
    }
}

impl Error for FileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.diagnostic)
    }
}

struct Source {
    name: Rc<str>,
    text: String,
}

struct OpenFile {
    file: FileId,
    parser: Parser<'static>,
    lex_error: Option<Diagnostic>,
    used: Vec<FileId>,
}

impl OpenFile {
    fn new(file: FileId, text: &str) -> Self {
        let (tokens, lex_error) = lexer::lex_until_error(text);
        Self {
            file,
            parser: Parser::new(tokens, None),
            lex_error,
            used: Vec::new(),
        }
    }

    fn next_use(&mut self) -> Result<Option<Name>, Diagnostic> {
        let next = self.parser.next_use();
        if !matches!(next, Ok(Some(_)))
            && let Some(error) = self.lex_error.take()
        {
            return Err(error);
        }
        next
    }
}

struct Loader<'a, S: SourceFiles> {
    files: &'a S,
    known: HashMap<S::Identity, FileId>,
    sources: Vec<Source>,
    records: Vec<HashMap<String, RecordId>>,
    record_count: usize,
    open: Vec<OpenFile>,
    modules: Vec<Module>,
}

impl<S: SourceFiles> Loader<'_, S> {
    fn open(&mut self, name: &str, text: String) -> FileId {
        let file = FileId(self.sources.len());
        self.open.push(OpenFile::new(file, &text));
        self.sources.push(Source {
            name: name.into(),
            text,
        });
        self.records.push(HashMap::new());
        file
    }

    fn load(&mut self) -> Result<(), (FileId, Diagnostic)> {
        while let Some(current) = self.open.last_mut() {
            let file = current.file;
            let step = match current.next_use() {
                Ok(Some(path)) => self.follow(file, &path),
                Ok(None) => self.finish(),
                Err(error) => Err(error),
            };
            step.map_err(|diagnostic| (file, diagnostic))?;
        }
        Ok(())
    }

    fn follow(&mut self, user: FileId, path: &Name) -> Result<(), Diagnostic> {
        let current = self.open.len() - 1;
        let used = self.used_file(user, path)?;
        self.open[current].used.push(used);
        Ok(())
    }

    fn used_file(&mut self, user: FileId, path: &Name) -> Result<FileId, Diagnostic> {
        let name = resolve(&self.sources[user.0].name, &path.text);
        let unusable = |error| unusable_file(path, error);
        if self.known.is_empty() {
            let start = self.files.identify(None).map_err(unusable)?;
            self.known.insert(start, START_FILE);
        }
        let identity = self.files.identify(Some(&name)).map_err(unusable)?;
        if let Some(&used) = self.known.get(&identity) {
            self.reject_cycle(used, path)?;
            return Ok(used);
        }
        let text = self.files.read(&name).map_err(unusable)?;
        let used = self.open(&name, text);
        self.known.insert(identity, used);
        Ok(used)
    }

    fn reject_cycle(&self, used: FileId, path: &Name) -> Result<(), Diagnostic> {
        let Some(first) = self.open.iter().position(|open| open.file == used) else {
            return Ok(());
        };
        let name = |file: FileId| self.sources[file.0].name.as_ref();
        let mut circle: Vec<_> = self.open[first + 1..]
            .iter()
            .map(|open| name(open.file))
            .collect();
        circle.push(name(used));
        Err(Diagnostic::syntax(
            path.position,
            format!(
                "files cannot use each other: {} uses {}",
                name(used),
                circle.join(", which uses ")
            ),
        ))
    }

    fn finish(&mut self) -> Result<(), Diagnostic> {
        let OpenFile {
            file,
            mut parser,
            used,
            ..
        } = self.open.pop().expect("the file being read is open");
        let mut listed = HashMap::new();
        for (line, used) in parser.uses().iter().zip(&used) {
            let records = &self.records[used.0];
            listed.extend(line.names.iter().filter_map(|name| {
                let record = records.get(&name.text)?;
                Some((name.text.clone(), *record))
            }));
        }
        parser.set_records(listed, self.record_count);
        let program = if file == START_FILE {
            parser.program()?
        } else {
            parser.declarations()?
        };
        self.record_count += program.record_names.len();
        self.records[file.0] = program
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::Record(record) => Some((record.name.text.clone(), record.id)),
                _ => None,
            })
            .collect();
        self.modules.push(Module {
            file,
            used,
            program,
        });
        Ok(())
    }
}

fn unusable_file(path: &Name, error: io::Error) -> Diagnostic {
    let Name { text, position } = path;
    match error.kind() {
        io::ErrorKind::NotFound => Diagnostic::missing_file(*position, text),
        io::ErrorKind::InvalidData => Diagnostic::syntax(
            *position,
            format!("source file '{text}' must contain valid UTF-8"),
        ),
        _ => Diagnostic::syntax(*position, format!("could not read '{text}': {error}")),
    }
}

fn resolve(user: &str, path: &str) -> String {
    let folder = user.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

pub(crate) fn validate(
    start_name: &str,
    start_text: String,
    files: &impl SourceFiles,
) -> Result<ValidatedProgram, FileError> {
    let mut loader = Loader {
        files,
        known: HashMap::new(),
        sources: Vec::new(),
        records: Vec::new(),
        record_count: 0,
        open: Vec::new(),
        modules: Vec::new(),
    };
    loader.open(start_name, start_text);
    let loaded = loader.load();
    let Loader {
        mut sources,
        modules,
        ..
    } = loader;
    let names = sources
        .iter()
        .map(|source| Rc::clone(&source.name))
        .collect();
    loaded
        .and_then(|()| validate::validate_files(modules, names))
        .map_err(|(file, diagnostic)| {
            let source = sources.swap_remove(file.0);
            FileError {
                file: (file != START_FILE).then(|| source.name.to_string()),
                source_text: source.text,
                diagnostic,
            }
        })
}
