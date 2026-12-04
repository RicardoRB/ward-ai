//! Running a Ward program (a jar or a binary) and the small helpers every check shares.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// A Ward program given as a command line, split on whitespace (no quoting: paths with spaces
/// need a wrapper script). `java -jar ward-cli/target/ward.jar` is the reference.
#[derive(Clone, Debug)]
pub struct Ward(Vec<String>);

impl Ward {
    pub fn parse(line: &str) -> Result<Ward, String> {
        let parts: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        if parts.is_empty() {
            return Err("empty command".to_owned());
        }
        Ok(Ward(parts))
    }

    /// Runs `ward check --format json --max-findings 0 <extra>` in `dir`; returns stdout.
    /// The exit code is not an error: a failed gate exits non-zero.
    pub fn check_json(&self, dir: &Path, extra: &[&str]) -> Result<String, String> {
        let mut command = Command::new(&self.0[0]);
        command
            .args(&self.0[1..])
            .args(["check", "--format", "json", "--max-findings", "0"])
            .args(extra)
            .current_dir(dir);
        let output = command
            .output()
            .map_err(|error| format!("cannot start {}: {error}", self.0[0]))?;
        String::from_utf8(output.stdout).map_err(|error| format!("stdout is not UTF-8: {error}"))
    }
}

/// A scratch directory below the system temp folder, removed on drop.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(label: &str) -> io::Result<Scratch> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "ward-parity-{}-{}-{label}",
            std::process::id(),
            number
        ));
        fs::create_dir_all(&path)?;
        Ok(Scratch(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Copies a directory tree; `skip` names directory or file names that are left out.
pub fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target, skip)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Runs `work` over `items` on `jobs` threads; results come back in input order.
pub fn parallel<T: Sync, R: Send>(
    items: &[T],
    jobs: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    let Some(item) = items.get(index) else { break };
                    let result = work(item);
                    results.lock().expect("results lock").push((index, result));
                }
            });
        }
    });
    let mut collected = results.into_inner().expect("results lock");
    collected.sort_by_key(|(index, _)| *index);
    collected.into_iter().map(|(_, result)| result).collect()
}

/// The standard `ward.toml` that enables exactly the given gates (`name=type`) for `default`.
pub fn ward_toml(gates: &[(&str, &str)]) -> String {
    let mut text = String::from("version = 2\n");
    for (name, kind) in gates {
        text.push_str(&format!(
            "[checks.{name}]\nenabled = true\nuses = \"{kind}\"\nprofiles = [\"default\"]\n"
        ));
    }
    text
}
