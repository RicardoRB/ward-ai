fn greet(name: &str, count: u32) -> String {
    format!("hello {name}, you have {count} new messages")
}

fn show(name: &str) {
    println!("{name}");
}

fn repeat() -> &'static str {
    "a{3}"
}

fn plain() -> &'static str {
    "no braces here"
}

#[deprecated(note = "use {other}")]
fn old() {}

// let t = "hello {name}";
fn notes() {
    let numbered = "{0}";
    let _ = numbered;
}
