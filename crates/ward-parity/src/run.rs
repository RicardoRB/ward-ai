//! Running a Ward program (a jar or a binary) and the small helpers every check shares.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// A Ward program given as a command line, split on whitespace (no quoting: paths with spaces
/// need a wrapper script). `java -jar ward-cli/target/ward.jar` is the reference. A relative path
/// to the program is taken from the folder of the caller: each check runs in a scratch project.
#[derive(Clone, Debug)]
pub struct Ward(Vec<String>);

impl Ward {
    pub fn parse(line: &str) -> Result<Ward, String> {
        let mut parts: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        let Some(program) = parts.first_mut() else {
            return Err("empty command".to_owned());
        };
        // A bare name is looked up on the search path.
        if Path::new(program.as_str()).components().count() > 1 {
            let absolute = std::path::absolute(program.as_str()).map_err(|e| e.to_string())?;
            *program = absolute.to_string_lossy().into_owned();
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
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::warn!("event=scratch-remove-failed path={} error={error}", self.0.display());
        }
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
                    results
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((index, result));
                }
            });
        }
    });
    let mut collected = results.into_inner().unwrap_or_else(PoisonError::into_inner);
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

/// Writes one line to the report. A closed pipe is not an error of the check, so it is ignored.
macro_rules! say {
    ($out:expr, $($arg:tt)*) => {{
        let _ = writeln!($out, $($arg)*);
    }};
}
pub(crate) use say;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_command_line_and_rejects_an_empty_one() {
        assert_eq!(
            Ward::parse("java -jar x.jar").unwrap().0,
            vec!["java", "-jar", "x.jar"]
        );
        assert!(Ward::parse("   ").is_err());
    }

    #[test]
    fn a_relative_program_path_does_not_depend_on_the_scratch_folder() {
        let relative = Ward::parse("target/release/ward --x").unwrap().0;
        assert!(Path::new(&relative[0]).is_absolute(), "{relative:?}");
        assert!(Path::new(&relative[0]).ends_with("target/release/ward"));
        assert_eq!(Ward::parse("ward").unwrap().0, vec!["ward"]);
    }

    #[test]
    fn a_missing_program_names_itself() {
        let ward = Ward::parse("/nonexistent/ward").unwrap();
        let error = ward.check_json(Path::new("."), &[]).unwrap_err();
        assert!(error.starts_with("cannot start "), "{error}");
        assert!(error.contains("nonexistent"), "{error}");
    }

    #[test]
    fn copies_a_tree_without_the_skipped_names() {
        let from = Scratch::new("from").unwrap();
        let to = Scratch::new("to").unwrap();
        fs::create_dir_all(from.path().join("keep/target")).unwrap();
        fs::write(from.path().join("keep/a.txt"), "a").unwrap();
        fs::write(from.path().join("keep/target/b.txt"), "b").unwrap();
        copy_tree(from.path(), &to.path().join("out"), &["target"]).unwrap();
        assert!(to.path().join("out/keep/a.txt").is_file());
        assert!(!to.path().join("out/keep/target").exists());
    }

    #[test]
    fn parallel_keeps_the_input_order() {
        let items: Vec<u32> = (0..20).collect();
        assert_eq!(
            parallel(&items, 4, |n| n * 2),
            (0..20).map(|n| n * 2).collect::<Vec<_>>()
        );
        assert_eq!(parallel(&items[..1], 0, |n| *n), vec![0]);
    }

    #[test]
    fn writes_one_table_per_gate() {
        let text = ward_toml(&[("ward", "ward"), ("fmt", "ward-format")]);
        assert!(text.starts_with("version = 2\n[checks.ward]"));
        assert!(text.contains("[checks.fmt]\nenabled = true\nuses = \"ward-format\""));
    }

    #[test]
    fn a_scratch_directory_is_removed_on_drop() {
        let path = {
            let scratch = Scratch::new("drop").unwrap();
            assert!(scratch.path().is_dir());
            scratch.path().to_path_buf()
        };
        assert!(!path.exists());
    }
}
