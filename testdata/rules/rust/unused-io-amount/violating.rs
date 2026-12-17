use std::io::{Read, Write};

fn copy(input: &mut impl Read, output: &mut impl Write) -> std::io::Result<()> {
    let mut buffer = [0u8; 8];
    input.read(&mut buffer)?;
    output.write(&buffer).unwrap();
    Ok(())
}
