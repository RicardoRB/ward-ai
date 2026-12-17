use std::fs::File;
use std::io::Read;

fn load(path: &str) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    let note = "File::open(path)?.read_to_string(&mut text)";
    // File::open(path)?.read_to_string(&mut text)
    let _ = note;
    std::fs::read_to_string(path)
}
