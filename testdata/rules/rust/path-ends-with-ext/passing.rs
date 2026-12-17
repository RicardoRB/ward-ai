use std::path::Path;

pub fn is_rust(name: &str) -> bool {
    let text = "Path::new(name).ends_with(\".rs\")";
    // Path::new(name).ends_with(".rs")
    let _ = text;
    Path::new(name).extension().is_some_and(|e| e == "rs") || name.ends_with(".rs") || Path::new(name).ends_with("lib.rs")
}
