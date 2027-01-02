//! Running one of the shell scripts that map changed paths to what a workflow has to run.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The root of the repository.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The lines `sh <script>` prints when it reads `paths`, one per line, in the repository root.
pub fn lines(script: &[&str], paths: &[&str]) -> Vec<String> {
    let mut child = Command::new("sh")
        .args(script)
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sh");
    child.stdin.take().expect("stdin").write_all(paths.join("\n").as_bytes()).expect("paths");
    let output = child.wait_with_output().expect("output");
    assert!(output.status.success());
    String::from_utf8(output.stdout).expect("utf-8").lines().map(str::to_owned).collect()
}
