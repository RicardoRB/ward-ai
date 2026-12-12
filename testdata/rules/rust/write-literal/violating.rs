use std::fmt::Write;

fn show(out: &mut String) {
    write!(out, "name: {}", "ward").unwrap();
    writeln!(out, "{} done", "all").unwrap();
}
