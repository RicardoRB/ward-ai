fn copy(value: &Option<String>) -> Option<String> {
    value.as_ref().cloned()
}
