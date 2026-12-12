use std::fmt::Write;

fn build(out: &mut String, name: &str) {
    write!(out, "hello {name}").unwrap();
    out.push_str("plain");
    out.push_str(&name.to_uppercase());
}

fn text() -> &'static str {
    "out.push_str(&format!(\"a\"))"
}
// out.push_str(&format!("a"))
