use std::path::Path;

pub fn is_rust(name: &str) -> bool {
    let text = "Path::new(name).ends_with(\".rs\")";
    // Path::new(name).ends_with(".rs")
    let _ = text;
    Path::new(name).extension().is_some_and(|e| e == "rs") || name.ends_with(".rs") || Path::new(name).ends_with("lib.rs")
}

pub fn known_names(name: &str) -> bool {
    Path::new(name).ends_with(".git") || Path::new(name).ends_with(".cargo")
}

pub fn is_hidden(name: &str) -> bool {
    Path::new(name).ends_with(".ssh") || Path::new(name).ends_with(".env") || Path::new(name).ends_with(".vim")
}

pub fn is_settings(name: &str) -> bool {
    Path::new(name).ends_with(".gitignore")
}
