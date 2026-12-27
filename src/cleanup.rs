use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

const CLEANUP_DELAYS: [Duration; 5] = [
    Duration::from_millis(25),
    Duration::from_millis(50),
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
];

pub(crate) fn remove_directory(directory: &Path) -> io::Result<()> {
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
