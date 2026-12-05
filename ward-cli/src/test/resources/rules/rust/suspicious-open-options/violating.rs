use std::fs::{File, OpenOptions};
use std::io;

pub fn creates_without_truncate(path: &str) -> io::Result<File> {
    OpenOptions::new().write(true).create(true).open(path)
}

pub fn split_across_lines(path: &str) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(path)
}

pub fn explicit_false(path: &str) -> io::Result<File> {
    OpenOptions::new().create(true).truncate(false).open(path)
}
