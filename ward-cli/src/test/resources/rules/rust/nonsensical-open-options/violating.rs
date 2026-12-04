use std::fs::{File, OpenOptions};
use std::io;

pub fn read_truncate() -> io::Result<File> {
    OpenOptions::new().read(true).truncate(true).open("a.txt")
}

pub fn append_truncate() -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .append(true)
        .truncate(true)
        .open("b.txt")
}

pub fn qualified() -> io::Result<File> {
    std::fs::OpenOptions::new().truncate(true).read(true).open("c.txt")
}

pub fn from_file() -> io::Result<File> {
    File::options().read(true).truncate(true).open("d.txt")
}
