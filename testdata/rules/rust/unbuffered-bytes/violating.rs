use std::fs::File;
use std::io::Read;

fn sum(path: &str) -> std::io::Result<u32> {
    let mut total = 0;
    for byte in File::open(path)?.bytes() {
        total += u32::from(byte?);
    }
    let _ = File::open(path).unwrap().bytes();
    Ok(total)
}
