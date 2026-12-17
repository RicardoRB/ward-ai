fn is_source(name: &str, path: String) -> bool {
    let lowered = name.to_lowercase().ends_with(".rs");
    let ascii = path.to_ascii_lowercase().ends_with(".json");
    let suffix = name.ends_with("_test");
    let long = name.ends_with(".backup-file");
    let component = std::path::Path::new(name).ends_with(".rs") || std::path::PathBuf::from(name).ends_with(".json");
    let text = "name.ends_with(\".rs\")";
    // name.ends_with(".rs")
    let _ = text;
    component || lowered || ascii || suffix || long
}
