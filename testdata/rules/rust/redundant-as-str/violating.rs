fn bytes(text: String) -> usize {
    text.as_str().as_bytes().len()
}

fn empty(text: String) -> bool {
    text.as_str().is_empty()
}

struct Config {
    name: String,
}

fn length(config: &Config) -> usize {
    let made = String::from("x");
    config.name.as_str().len() + made.as_str().len()
}

fn made(value: u32) {
    let shown = value.to_string();
    let _ = shown.as_str().len();
    let label = format!("{value}");
    let _ = label.as_str().is_empty();
}

fn made_by_methods(name: &str, parts: Vec<String>) {
    let lower = name.to_lowercase();
    let _ = lower.as_str().len();
    let replaced = name.replace('a', "b");
    let _ = replaced.as_str().len();
    let joined = parts.join(", ");
    let _ = joined.as_str().len();
}

fn static_str(name: &'static str) {
    let lower = name.to_lowercase();
    let _ = lower.as_str().len();
}

fn borrowed_str<'a>(name: &'a str) {
    let upper = name.to_uppercase();
    let _ = upper.as_str().len();
}

fn cow_str(name: Cow<str>) {
    let lower = name.to_lowercase();
    let _ = lower.as_str().len();
}

fn cow_with_a_lifetime(name: &Cow<'_, str>) {
    let lower = name.to_lowercase();
    let _ = lower.as_str().len();
}
