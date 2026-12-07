use std::fmt::Write;

pub fn hello(out: &mut String) {
    let _ = writeln!(out, "hello");
}

pub fn crlf(out: &mut String) {
    let _ = write!(out, "a\r\n");
}
