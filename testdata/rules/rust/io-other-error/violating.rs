use std::io::{Error, ErrorKind};

fn failure() -> Error {
    Error::new(ErrorKind::Other, "failed")
}

fn qualified() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Other, "failed")
}
