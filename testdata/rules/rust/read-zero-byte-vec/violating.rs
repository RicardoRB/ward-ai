use std::io::Read;

fn from_new(mut reader: impl Read) -> std::io::Result<usize> {
    let mut buffer = Vec::new();
    reader.read(&mut buffer)
}

fn from_capacity(mut reader: impl Read, size: usize) -> std::io::Result<()> {
    let mut data = Vec::with_capacity(size);
    reader.read_exact(&mut data)?;
    Ok(())
}

fn from_macro(mut reader: impl Read) -> std::io::Result<usize> {
    let mut chunk = vec![];
    let count = reader.read(&mut chunk)?;
    Ok(count)
}
