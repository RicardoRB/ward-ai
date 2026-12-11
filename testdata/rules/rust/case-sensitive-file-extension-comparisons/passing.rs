fn is_source(name: &str, path: String) -> bool {
    let lowered = name.to_lowercase().ends_with(".rs");
    let ascii = path.to_ascii_lowercase().ends_with(".json");
    let suffix = name.ends_with("_test");
    let long = name.ends_with(".backup-file");
    let text = "name.ends_with(\".rs\")";
    // name.ends_with(".rs")
    let _ = text;
    lowered || ascii || suffix || long
}
