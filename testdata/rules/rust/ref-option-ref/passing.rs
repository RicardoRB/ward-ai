fn first(value: Option<&str>) -> usize {
    value.map_or(0, str::len)
}

fn owned(value: &Option<String>) -> usize {
    value.as_ref().map_or(0, String::len)
}

fn text() -> &'static str {
    "&Option<&str>"
}
// &Option<&str>
