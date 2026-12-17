fn first(value: &Option<&str>) -> usize {
    value.map_or(0, str::len)
}
