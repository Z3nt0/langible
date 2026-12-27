use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::cleanup::remove_directory;

const ENTRY_LIMIT: usize = 32;
const PARTIAL_PREFIX: &str = ".partial-";
const RECORD: &str = "record";

static NEXT_PARTIAL: AtomicU64 = AtomicU64::new(0);

pub(crate) struct Entry {
    root: PathBuf,
    key: String,
    inputs: String,
}

impl Entry {
    pub(crate) fn locate(flags: &[&str], rust_source: &str) -> Option<Self> {
        let root = root()?;
        let inputs = format!(
            "{}-{}\n{}\n{rust_source}",
            env::consts::ARCH,
            env::consts::OS,
            flags.join(" ")
        );
        let key = format!("{:016x}", fnv1a(inputs.as_bytes()));
        Some(Self { root, key, inputs })
    }

    pub(crate) fn exists(&self) -> bool {
        self.directory().exists()
    }

    pub(crate) fn executable(&self, rustc_version: &str) -> Option<PathBuf> {
        let executable = executable_in(&self.directory());
        let contents = fs::read(&executable).ok()?;
        let record = fs::read_to_string(self.directory().join(RECORD)).ok()?;
        (record == self.record(rustc_version, &contents)).then_some(executable)
    }

    pub(crate) fn store(&self, rustc_version: &str, executable: &Path) -> bool {
        self.try_store(rustc_version, executable).is_ok()
    }

    fn try_store(&self, rustc_version: &str, executable: &Path) -> io::Result<()> {
        if self.executable(rustc_version).is_some() {
            return Ok(());
        }
        fs::create_dir_all(&self.root)?;
        let partial = self.root.join(format!(
            "{PARTIAL_PREFIX}{}-{}",
            process::id(),
            NEXT_PARTIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&partial)?;
        if let Err(error) = self.publish(&partial, rustc_version, executable) {
            remove_directory(&partial)?;
            return Err(error);
        }
        remove_oldest(&self.root, ENTRY_LIMIT)
    }

    fn publish(&self, partial: &Path, rustc_version: &str, executable: &Path) -> io::Result<()> {
        fs::copy(executable, executable_in(partial))?;
        fs::write(
            partial.join(RECORD),
            self.record(rustc_version, &fs::read(executable)?),
        )?;
        let directory = self.directory();
        if directory.exists() {
            fs::remove_dir_all(&directory)?;
        }
        fs::rename(partial, directory)
    }

    fn directory(&self) -> PathBuf {
        self.root.join(&self.key)
    }

    fn record(&self, rustc_version: &str, executable: &[u8]) -> String {
        format!(
            "{rustc_version}\n{:016x}\n{}",
            fnv1a(executable),
            self.inputs
        )
    }
}

fn executable_in(directory: &Path) -> PathBuf {
    directory.join(format!("program{}", env::consts::EXE_SUFFIX))
}

fn root() -> Option<PathBuf> {
    let variable = |name| env::var_os(name).filter(|value| !value.is_empty());
    if variable("LANGIBLE_NO_CACHE").is_some() {
        return None;
    }
    let directory = if let Some(directory) = variable("LANGIBLE_CACHE_DIR") {
        PathBuf::from(directory)
    } else if cfg!(windows) {
        PathBuf::from(variable("LOCALAPPDATA")?).join("langible")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(variable("HOME")?).join("Library/Caches/langible")
    } else if let Some(directory) = variable("XDG_CACHE_HOME") {
        PathBuf::from(directory).join("langible")
    } else {
        PathBuf::from(variable("HOME")?).join(".cache/langible")
    };
    std::path::absolute(directory).ok()
}

fn remove_oldest(root: &Path, limit: usize) -> io::Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if is_entry_name(&entry.file_name().to_string_lossy()) {
            entries.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    entries.sort();
    let excess = entries.len().saturating_sub(limit);
    for (_, path) in &entries[..excess] {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn is_entry_name(name: &str) -> bool {
    name.starts_with(PARTIAL_PREFIX)
        || (name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::process;
    use std::time::Duration;

    use super::{fnv1a, remove_oldest};

    #[test]
    fn hashes_match_the_published_fnv1a_vectors() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn removes_the_oldest_entries_and_leaves_unrelated_files() {
        let root = env::temp_dir().join(format!("langible-cache-limit-{}", process::id()));
        fs::create_dir(&root).expect("the cache directory can be created");
        let names = ["000000000000000a", ".partial-1-0", "000000000000000b"];
        for name in names {
            fs::create_dir(root.join(name)).expect("an entry can be created");
            std::thread::sleep(Duration::from_millis(30));
        }
        fs::write(root.join("notes.txt"), "keep").expect("an unrelated file can be written");
        remove_oldest(&root, 1).expect("old entries can be removed");
        let mut left: Vec<_> = fs::read_dir(&root)
            .expect("the cache is readable")
            .map(|entry| entry.expect("the entry is readable").file_name())
            .collect();
        left.sort();
        fs::remove_dir_all(&root).expect("the cache directory can be removed");
        assert_eq!(left, ["000000000000000b", "notes.txt"]);
    }
}
