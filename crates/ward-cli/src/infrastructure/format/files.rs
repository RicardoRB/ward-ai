//! Reads source files as strict UTF-8 and rewrites them through a temporary file beside them.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::config::WardError;
use crate::domain::format::{SourceReader, SourceSink, SourceText};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const BYTE_ORDER_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];
const TEMP_PREFIX: &str = ".ward-format-";
const TEMP_SUFFIX: &str = ".tmp";

/// The source files on disk.
pub struct FileSystemSourceFiles;

impl SourceReader for FileSystemSourceFiles {
    fn read(&self, file: &Path) -> Result<SourceText, WardError> {
        let bytes = fs::read(file).map_err(|_| WardError::new(format!("Could not read {}.", file.display())))?;
        let byte_order_mark = bytes.starts_with(&BYTE_ORDER_MARK);
        let body = if byte_order_mark { &bytes[BYTE_ORDER_MARK.len()..] } else { &bytes[..] };
        let text = std::str::from_utf8(body)
            .map_err(|_| WardError::new(format!("Could not read {} as UTF-8.", file.display())))?;
        let symbolic_link = fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_symlink());
        Ok(SourceText { text: text.to_owned(), byte_order_mark, symbolic_link })
    }
}

impl SourceSink for FileSystemSourceFiles {
    fn persist(&self, file: &Path, text: &str, byte_order_mark: bool) -> Result<(), WardError> {
        if fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(WardError::new(format!("{}: symbolic link, not rewritten", file.display())));
        }
        let temporary = temporary_beside(file)?;
        let result = write_and_replace(&temporary, file, text, byte_order_mark);
        if result.is_err() {
            best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
            return Err(WardError::new(format!("Could not write {}.", file.display())));
        }
        Ok(())
    }
}

fn write_and_replace(temporary: &Path, file: &Path, text: &str, byte_order_mark: bool) -> std::io::Result<()> {
    let mut handle = fs::OpenOptions::new().write(true).create_new(true).open(temporary)?;
    if byte_order_mark {
        handle.write_all(&BYTE_ORDER_MARK)?;
    }
    handle.write_all(text.as_bytes())?;
    drop(handle);
    fs::set_permissions(temporary, fs::metadata(file)?.permissions())?;
    fs::rename(temporary, file)
}

fn temporary_beside(file: &Path) -> Result<PathBuf, WardError> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let parent = std::path::absolute(file).ok().and_then(|path| path.parent().map(Path::to_path_buf));
    let name = format!("{TEMP_PREFIX}{}-{}{TEMP_SUFFIX}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
    parent
        .map(|dir| dir.join(name))
        .ok_or_else(|| WardError::new(format!("Could not create a temporary file beside {}.", file.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-files-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_is_read_with_its_byte_order_mark_removed() {
        let dir = directory("read");
        fs::write(dir.join("a.py"), b"\xEF\xBB\xBFx = 1\n").unwrap();
        let source = FileSystemSourceFiles.read(&dir.join("a.py")).unwrap();
        assert_eq!((source.text.as_str(), source.byte_order_mark, source.symbolic_link), ("x = 1\n", true, false));
        fs::write(dir.join("b.py"), "é").unwrap();
        assert!(!FileSystemSourceFiles.read(&dir.join("b.py")).unwrap().byte_order_mark);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn a_file_that_is_not_utf_8_or_is_missing_is_an_error() {
        let dir = directory("bad");
        fs::write(dir.join("a.py"), b"\xFF\xFE").unwrap();
        let bad = FileSystemSourceFiles.read(&dir.join("a.py")).unwrap_err().0;
        assert_eq!(bad, format!("Could not read {} as UTF-8.", dir.join("a.py").display()));
        let missing = FileSystemSourceFiles.read(&dir.join("none.py")).unwrap_err().0;
        assert_eq!(missing, format!("Could not read {}.", dir.join("none.py").display()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn persist_replaces_the_file_with_the_mark_and_keeps_permissions() {
        let dir = directory("persist");
        let file = dir.join("a.py");
        fs::write(&file, "old").unwrap();
        FileSystemSourceFiles.persist(&file, "new\n", true).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"\xEF\xBB\xBFnew\n");
        FileSystemSourceFiles.persist(&file, "x\n", false).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"x\n");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_not_rewritten_and_is_reported_when_read() {
        let dir = directory("link");
        fs::write(dir.join("real.py"), "x = 1\n").unwrap();
        std::os::unix::fs::symlink(dir.join("real.py"), dir.join("link.py")).unwrap();
        assert!(FileSystemSourceFiles.read(&dir.join("link.py")).unwrap().symbolic_link);
        let error = FileSystemSourceFiles.persist(&dir.join("link.py"), "y", false).unwrap_err().0;
        assert!(error.ends_with("symbolic link, not rewritten"), "{error}");
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn writing_to_a_missing_folder_is_an_error() {
        let dir = directory("missing");
        let error = FileSystemSourceFiles.persist(&dir.join("gone/a.py"), "y", false).unwrap_err().0;
        assert!(error.starts_with("Could not write "), "{error}");
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }
}
