fn greet(name: &str, count: u32) -> String {
    let template = "hello {name}, you have {count} new messages";
    let _ = (name, count);
    template.to_owned()
}

fn width(amount: f64) -> &'static str {
    "value: {amount:>8}"
}

fn bound(user: &str) {
    let id = 7;
    send("/users/{id}");
    for row in rows(user) {
        send(r"row {row:?} of {user}");
    }
    if let Some(found) = lookup(id) {
        send("found {found}");
    }
    match lookup(id) {
        Some(value) => send("caf\u{e9} {value}"),
        None => {}
    }
    names().for_each(|entry| send("{entry}"));
}
