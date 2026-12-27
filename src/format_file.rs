use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(0);

fn temporary_file(target: &Path) -> io::Result<(PathBuf, File)> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);

    for _ in 0..100 {
        let path = target.with_file_name(format!(
            ".langible-format-{}-{}",
            std::process::id(),
            NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
        ));
        match options.open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no available temporary file name",
    ))
}

fn remove_temporary(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(path)?.permissions();
        if permissions.readonly() {
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
        }
    }
    fs::remove_file(path)
}

pub fn replace(path: &Path, original: &str, formatted: &str) -> io::Result<()> {
    let target = fs::canonicalize(path)?;
    let permissions = fs::metadata(&target)?.permissions();
    let (temporary, mut file) = temporary_file(&target)?;
    let staged = file
        .write_all(formatted.as_bytes())
        .and_then(|()| file.set_permissions(permissions))
        .and_then(|()| file.sync_all());
    drop(file);

    let result = staged.and_then(|()| {
        if fs::canonicalize(path)? != target || fs::read(&target)? != original.as_bytes() {
            return Err(io::Error::other("source changed while formatting"));
        }
        fs::rename(&temporary, &target)
    });
    let Err(error) = result else {
        return Ok(());
    };
    if let Err(cleanup) = remove_temporary(&temporary) {
        return Err(io::Error::new(
            error.kind(),
            format!(
                "{error}; could not remove temporary file '{}': {cleanup}",
                temporary.display()
            ),
        ));
    }
    Err(error)
}
