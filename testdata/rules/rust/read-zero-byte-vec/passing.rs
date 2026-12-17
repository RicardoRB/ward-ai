use std::io::Read;

fn sized(mut reader: impl Read, size: usize) -> std::io::Result<usize> {
    let mut buffer = vec![0; size];
    reader.read(&mut buffer)
}

fn resized(mut reader: impl Read, size: usize) -> std::io::Result<usize> {
    let mut buffer = Vec::new();
    buffer.resize(size, 0);
    reader.read(&mut buffer)
}

fn to_the_end(mut reader: impl Read) -> std::io::Result<Vec<u8>> {
    let mut buffer = Vec::new();
    reader.read_to_string(&mut String::new())?;
    Ok(buffer)
}

fn text() {
    let note = "let mut v = Vec::new(); reader.read(&mut v);";
    // let mut v = Vec::new(); reader.read(&mut v);
    let _ = note;
}

fn whole(mut reader: impl Read) -> std::io::Result<Vec<u8>> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    Ok(buffer)
}
