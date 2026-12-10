use std::fmt::Write;

pub fn hello(out: &mut String) {
    let _ = write!(out, "hello\n");
}

pub fn escaped_backslash(out: &mut String) {
    let _ = write!(out, "a\\r\n");
}
