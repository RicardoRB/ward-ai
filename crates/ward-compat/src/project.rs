//! A scratch project that a driver copies a fixture into and runs Ward in.

use crate::process::{Env, Run, exec};
use crate::report::Report;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A temporary project directory, deleted on drop so a run does not fill the disk.
pub struct Project {
    dir: PathBuf,
    ward: PathBuf,
    env: Env,
}

impl Project {
    /// A new empty project that runs `ward` with `env` added.
    pub fn new(ward: &Path, env: Env) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir()
            .join(format!("ward-compat-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create the project");
        Project { dir, ward: ward.to_path_buf(), env }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.dir.join(relative)
    }

    pub fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
    }

    pub fn write(&self, relative: &str, text: &str) {
        let file = self.path(relative);
        fs::create_dir_all(file.parent().expect("a parent")).expect("create a folder");
        fs::write(file, text).unwrap_or_else(|e| panic!("{relative}: {e}"));
    }

    /// Copies the fixture tree `source` into the project, replacing what is there.
    pub fn copy_in(&self, source: &Path) {
        crate::tree::copy(source, &self.dir);
    }

    /// Runs `ward` with `args` in the project.
    pub fn ward(&self, args: &[&str]) -> Run {
        exec(&self.ward, args, &self.dir, &self.env)
    }

    /// Runs another program in the project with the same environment.
    pub fn run(&self, program: &str, args: &[&str]) -> Run {
        exec(Path::new(program), args, &self.dir, &self.env)
    }

    /// `git init`, as the formatter and the gates read `.gitignore` through Git.
    pub fn git_init(&self) {
        let run = self.run("git", &["init", "-q"]);
        assert_eq!(run.status, 0, "git init\n{}", run.output());
    }

    /// Runs `ward init` with `args` and fails with its output unless it exits 0.
    pub fn init(&self, args: &[&str]) -> Run {
        let run = self.ward(&[&["init"], args].concat());
        assert_eq!(run.status, 0, "init output:\n{}", run.output());
        run
    }

    /// `ward check --profile ci --format json`, with the run and its parsed report.
    pub fn check(&self) -> (Run, Report) {
        let run = self.ward(&["check", "--profile", "ci", "--format", "json"]);
        let report = Report::parse(&run.stdout).unwrap_or_else(|e| panic!("{e}\nstderr:\n{}", run.stderr));
        (run, report)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
