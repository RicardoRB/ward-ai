use std::fmt::Write;

fn show(out: &mut String, name: &str) {
    write!(out, "name: {}", name).unwrap();
    writeln!(out, "name: ward").unwrap();
    let text = "write!(out, \"{}\", \"ward\")";
    // write!(out, "{}", "ward");
    let _ = text;
}
