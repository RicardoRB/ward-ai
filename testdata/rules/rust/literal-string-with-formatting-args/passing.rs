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

fn no_binding() -> &'static str {
    "/users/{id}"
}

fn other_function_has_it() {
    let user = 1;
    fn route() -> &'static str {
        "/users/{user}"
    }
    send("{later}");
    let later = 2;
    {
        let inner = 3;
    }
    send("{inner}");
    send("{user} {missing}");
}

fn not_a_format(name: &str, path: &str, x: u32, a: u32) {
    send("{{name}}");
    send("${name}");
    send(r"\u{a}");
    send("\\u{a}");
    send(r"\p{a}");
    send("{name} {}");
    send("{name} {0}");
    send("{name} {a,x}");
    send("{name}{a,}");
    send("{\"name\": \"{name}\"}");
    send("{name} }");
    send("{ name }");
    send("{name:,}");
    send("{name:w$}");
    send(b"{name}");
}

fn searched(name: &str, x: u32, text: &str) {
    text.replace("{name}", name);
    text.replacen("{name}", name, 1);
    text.find("{name}");
    text.contains(&"{name}");
    text.starts_with("{name}");
    text.split_once("{name}");
    text.rsplitn(2, "{name}");
    text.strip_suffix("{name}");
    text.trim_end_matches("{name}");
    match text {
        "{name}" | "{x}" => {}
        _ => {}
    }
}

fn filled_by_the_code(name: &str, x: u32) -> String {
    let one = "hello {name}".replace("{n}", name);
    let two = "hello {name}".to_string().replace("{n}", name);
    let template = "value {x}";
    let out = template.to_owned().replace("{y}", "1");
    out
}

fn filled_by_a_lookup(name: &str) {
    let page = "<h1>{name}</h1>";
    render(page, &[("{name}", name)]);
}
