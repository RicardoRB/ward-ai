fn name() -> String {
    "ward".to_owned()
}

fn other() -> String {
    String::from("ward")
}

fn number() -> String {
    42.to_string()
}

fn text() -> &'static str {
    "\"ward\".to_string()"
}
// "ward".to_string()
