use std::fmt::Write;

pub fn blank(out: &mut String) {
    let _ = writeln!(out);
}

// let _ = writeln!(out, "");
pub const WARD_1032_IN_A_STRING: &str = r##"let _ = writeln!(out, "");"##;
