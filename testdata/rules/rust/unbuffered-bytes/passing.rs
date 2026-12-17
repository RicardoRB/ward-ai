use std::fs::File;
use std::io::{BufReader, Read};

fn sum(path: &str) -> std::io::Result<u32> {
    let mut total = 0;
    for byte in BufReader::new(File::open(path)?).bytes() {
        total += u32::from(byte?);
    }
    let note = "File::open(path)?.bytes()";
    // File::open(path)?.bytes()
    let _ = note;
    Ok(total)
}
