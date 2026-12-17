pub fn chained(text: &str) -> usize {
    text.as_ref().len()
}

pub fn from_string(text: &String) -> &str {
    text.as_ref()
}

pub fn owned(text: String) -> usize {
    let view: &str = text.as_ref();
    view.len()
}

pub fn option(value: &Option<String>) -> Option<&String> {
    value.as_ref()
}

pub fn unknown(value: &Missing) -> &Missing {
    value.as_ref()
}
