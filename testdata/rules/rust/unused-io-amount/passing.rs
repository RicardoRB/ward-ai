use std::io::{Read, Write};

fn copy(input: &mut impl Read, output: &mut impl Write) -> std::io::Result<usize> {
    let mut buffer = [0u8; 8];
    let count = input.read(&mut buffer)?;
    output.write_all(&buffer)?;
    input.read_exact(&mut buffer)?;
    let text = "input.read(&mut buffer)?;";
    // input.read(&mut buffer)?;
    let _ = text;
    Ok(count)
}
