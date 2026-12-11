fn copy(value: &Option<String>) -> Option<String> {
    value.clone()
}

fn viewed(value: &Option<String>) -> Option<&String> {
    value.as_ref()
}

fn text() -> &'static str {
    "value.as_ref().cloned()"
}
// value.as_ref().cloned()
