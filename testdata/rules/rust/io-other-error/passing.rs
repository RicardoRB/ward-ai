use std::io::{Error, ErrorKind};

fn failure() -> Error {
    Error::other("failed")
}

fn missing() -> Error {
    Error::new(ErrorKind::NotFound, "missing")
}

fn text() -> &'static str {
    "Error::new(ErrorKind::Other, \"failed\")"
}
// Error::new(ErrorKind::Other, "failed")
