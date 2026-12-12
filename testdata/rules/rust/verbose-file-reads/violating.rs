use std::fs::File;
use std::io::Read;

fn load(path: &str) -> std::io::Result<String> {
    let mut text = String::new();
    File::open(path)?.read_to_string(&mut text)?;
    let mut bytes = Vec::new();
    File::open(path).unwrap().read_to_end(&mut bytes)?;
    Ok(text)
}
