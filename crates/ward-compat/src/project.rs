//! A scratch project that a driver copies a fixture into and runs Ward in.

use crate::at;
use crate::process::{Env, Run, exec};
use crate::report::Report;
use std::fs;
use std::io;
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
    ///
    /// # Errors
    /// When the folder cannot be created.
    pub fn new(ward: &Path, env: Env) -> io::Result<Project> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir()
            .join(format!("ward-compat-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        }
        fs::create_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        Ok(Project { dir, ward: ward.to_path_buf(), env })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.dir.join(relative)
    }

    /// The text of the file `relative`.
    ///
    /// # Errors
    /// When it cannot be read.
    pub fn read(&self, relative: &str) -> io::Result<String> {
        fs::read_to_string(self.path(relative)).map_err(|e| at(Path::new(relative), &e))
    }

    /// Writes `text` to `relative`, creating its folder.
    ///
    /// # Errors
    /// When the folder or the file cannot be written.
    pub fn write(&self, relative: &str, text: &str) -> io::Result<()> {
        let file = self.path(relative);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| at(parent, &e))?;
        }
        fs::write(file, text).map_err(|e| at(Path::new(relative), &e))
    }

    /// Copies the fixture tree `source` into the project, replacing what is there.
    ///
    /// # Errors
    /// When a file cannot be copied.
    pub fn copy_in(&self, source: &Path) -> io::Result<()> {
        crate::tree::copy(source, &self.dir)
    }

    /// Runs `ward` with `args` in the project.
    ///
    /// # Errors
    /// When the binary cannot start.
    pub fn ward(&self, args: &[&str]) -> io::Result<Run> {
        exec(&self.ward, args, &self.dir, &self.env)
    }

    /// Runs another program in the project with the same environment.
    ///
    /// # Errors
    /// When the program cannot start.
    pub fn run(&self, program: &str, args: &[&str]) -> io::Result<Run> {
        exec(Path::new(program), args, &self.dir, &self.env)
    }

    /// `git init`, as the formatter and the gates read `.gitignore` through Git.
    ///
    /// # Errors
    /// When git cannot start or exits non-zero.
    pub fn git_init(&self) -> io::Result<()> {
        let run = self.run("git", &["init", "-q"])?;
        if run.status == 0 { Ok(()) } else { Err(io::Error::other(format!("git init\n{}", run.output()))) }
    }

    /// Runs `ward init` with `args` and fails with its output unless it exits 0.
    ///
    /// # Errors
    /// When the binary cannot start or exits non-zero.
    pub fn init(&self, args: &[&str]) -> io::Result<Run> {
        let run = self.ward(&[&["init"], args].concat())?;
        if run.status == 0 { Ok(run) } else { Err(io::Error::other(format!("init output:\n{}", run.output()))) }
    }

    /// `ward check --profile ci --format json`, with the run and its parsed report.
    ///
    /// # Errors
    /// When the binary cannot start or its output is not a report.
    pub fn check(&self) -> io::Result<(Run, Report)> {
        let run = self.ward(&["check", "--profile", "ci", "--format", "json"])?;
        let report = Report::parse(&run.stdout).map_err(|e| io::Error::other(format!("{e}\nstderr:\n{}", run.stderr)))?;
        Ok((run, report))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.dir) {
            log::debug!("event=scratch-clean result=failed error={error}");
        }
    }
}
