fn is_source(name: &str, path: String) -> bool {
    name.ends_with(".rs") || path.ends_with(".json")
}
