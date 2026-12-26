use std::fs::File;
use std::io::{Read, Write};

fn files(file: &mut File, sink: &mut dyn Write) -> std::io::Result<()> {
    let mut buffer = [0u8; 8];
    file.read(&mut buffer)?;
    sink.write(b"x").expect("written");
    Ok(())
}

fn buffers(bytes: &mut Vec<u8>, input: &mut &[u8]) {
    let mut buffer = [0u8; 8];
    bytes.write(&buffer).unwrap();
    input.read(&mut buffer).unwrap();
}
