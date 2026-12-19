fn first(value: Option<&str>) -> usize {
    value.map_or(0, str::len)
}

fn text() -> &'static str {
    "&Option<&str>"
}
// &Option<&str>
