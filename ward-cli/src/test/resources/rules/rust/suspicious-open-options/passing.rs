use std::fs::{File, OpenOptions};
use std::io;

pub fn truncates(path: &str) -> io::Result<File> {
    OpenOptions::new().write(true).create(true).truncate(true).open(path)
}

pub fn appends(path: &str) -> io::Result<File> {
    OpenOptions::new().append(true).create(true).open(path)
}

pub fn only_reads(path: &str) -> io::Result<File> {
    OpenOptions::new().read(true).open(path)
}

pub fn must_not_exist(path: &str) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

pub struct Opener;

impl Opener {
    pub fn create(&self, on: bool) -> &Opener {
        let _ = on;
        self
    }

    pub fn open(&self, path: &str) -> usize {
        path.len()
    }

    pub fn run(&self) -> usize {
        self.create(true).open("a")
    }
}
