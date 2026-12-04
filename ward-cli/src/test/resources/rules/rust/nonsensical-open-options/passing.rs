use std::fs::{File, OpenOptions};
use std::io;

pub fn write_truncate() -> io::Result<File> {
    OpenOptions::new().write(true).truncate(true).open("a.txt")
}

pub fn read_write_truncate() -> io::Result<File> {
    OpenOptions::new().read(true).write(true).truncate(true).open("b.txt")
}

pub fn read_only() -> io::Result<File> {
    OpenOptions::new().read(true).truncate(false).open("c.txt")
}

pub fn append_only() -> io::Result<File> {
    OpenOptions::new().append(true).create(true).open("d.txt")
}
