use std::path::Path;
use std::process::Command;

pub fn run(program: &str) {
    Command::new("ls").arg(&program).status().ok();
}

pub fn read(path: &Path) -> Vec<u8> {
    std::fs::read(&path).unwrap_or_default()
}

pub fn temporary() -> Vec<u8> {
    std::fs::read(&String::from("a.txt")).unwrap_or_default()
}

pub fn once(name: String) -> Vec<u8> {
    let owned = name + "x";
    std::fs::read(&owned).unwrap_or_default()
}

pub fn show<T: std::fmt::Display>(value: T) -> String {
    value.to_string()
}

pub fn shown(text: &str) -> String {
    show(&text)
}
