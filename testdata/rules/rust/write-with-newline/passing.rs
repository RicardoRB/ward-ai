use std::fmt::Write;

pub fn hello(out: &mut String) {
    let _ = writeln!(out, "hello");
}

pub fn crlf(out: &mut String) {
    let _ = write!(out, "a\r\n");
}

// let _ = write!(out, "hello\n");
pub const WARD_1032_IN_A_STRING: &str = r##"let _ = write!(out, "hello\n");"##;
