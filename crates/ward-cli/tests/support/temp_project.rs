//! A temporary project with a `ward.toml` and a `ward-architecture.toml`, removed when dropped.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct TempProject(PathBuf);

impl TempProject {
    /// A fresh project in the temporary folder, its folder named after `prefix`, with `architecture` as its architecture file.
    pub fn new(prefix: &str, architecture: &str) -> TempProject {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("{prefix}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clear stale temp dir");
        }
        let project = TempProject(root);
        project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\n");
        project.write("ward-architecture.toml", architecture);
        project
    }

    pub fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    /// The output (stdout then stderr) and the exit code of `ward <args> -C <project>`.
    pub fn ward(&self, args: &[&str]) -> (String, Option<i32>) {
        let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(args).arg("-C").arg(&self.0).env("WARD_NO_UPDATE_CHECK", "1").output().expect("ward runs");
        (format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)), output.status.code())
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("temp dir removal failed: {error}");
        }
    }
}
