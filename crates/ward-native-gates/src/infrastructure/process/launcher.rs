//! The file to start for a program name. `std::process::Command` on Windows finds `name.exe` on
//! the `PATH` but not the `.cmd` and `.bat` launchers that Maven, Gradle and npm install there.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// `program` itself, or on Windows, when it has no extension, the first `program` + `PATHEXT`
/// extension that exists: beside `program` when it names a folder (`./mvnw` → `./mvnw.cmd`), else in
/// the folders of `PATH` in order (`mvn` → `C:\maven\bin\mvn.cmd`).
pub fn launcher(program: &Path) -> PathBuf {
    if !cfg!(windows) {
        return program.to_path_buf();
    }
    let extensions = std::env::var_os("PATHEXT").unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".into());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    with_extension(program, &extensions, &folders, Path::is_file).unwrap_or_else(|| program.to_path_buf())
}

fn with_extension(program: &Path, extensions: &OsStr, folders: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    if program.extension().is_some() {
        return None;
    }
    let name = &program.file_name()?.to_string_lossy();
    let beside = program.parent().filter(|parent| !parent.as_os_str().is_empty());
    let searched: Vec<PathBuf> = beside.map_or_else(|| folders.to_vec(), |parent| vec![parent.to_path_buf()]);
    let extensions: Vec<String> = extensions.to_string_lossy().split(';').filter(|extension| !extension.is_empty()).map(str::to_ascii_lowercase).collect();
    searched.iter().flat_map(|folder| extensions.iter().map(move |extension| folder.join(format!("{name}{extension}")))).find(|candidate| exists(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(program: &str, files: &[&str]) -> Option<PathBuf> {
        let folders = [PathBuf::from("/a"), PathBuf::from("/b")];
        with_extension(Path::new(program), OsStr::new(".COM;.EXE;.BAT;.CMD"), &folders, |path| files.iter().any(|file| Path::new(file) == path))
    }

    #[test]
    fn a_name_takes_the_first_folder_of_the_path_then_the_first_extension() {
        assert_eq!(found("mvn", &["/b/mvn.exe", "/a/mvn.cmd"]), Some(PathBuf::from("/a/mvn.cmd")));
        assert_eq!(found("mvn", &["/a/mvn.cmd", "/a/mvn.exe"]), Some(PathBuf::from("/a/mvn.exe")));
    }

    #[test]
    fn a_path_with_a_folder_looks_only_beside_it() {
        assert_eq!(found("./mvnw", &["./mvnw.cmd", "/a/mvnw.cmd"]), Some(PathBuf::from("./mvnw.cmd")));
    }

    #[test]
    fn an_extension_or_no_match_keeps_the_program() {
        assert_eq!(found("mvn.cmd", &["/a/mvn.cmd.cmd"]), None);
        assert_eq!(found("mvn", &["/a/gradle.cmd"]), None);
        assert_eq!(launcher(Path::new("tool")).file_name(), Some(OsStr::new("tool")));
    }
}
