//! Atomic file writes, shared by the disk history (SPEC-0008 §3.6) and the
//! settings file (SPEC-0013 §3.2): a crash mid-write never leaves a truncated
//! file behind.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// `create_dir_all` on the parent, write `<file>.tmp`, `sync_all`, then
/// `rename` over the real file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = tmp_path(path);
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// `<path>.tmp`.
pub fn tmp_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join(format!("bb-atomic-{}", std::process::id()));
        let path = dir.join("nested/file.json");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert!(!tmp_path(&path).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
