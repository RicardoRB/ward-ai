use std::io::{Seek, SeekFrom};

fn position(file: &mut std::fs::File) -> u64 {
    file.stream_position().unwrap()
}

fn forward(file: &mut std::fs::File) {
    file.seek(SeekFrom::Current(4)).unwrap();
}

fn text() -> &'static str {
    "f.seek(SeekFrom::Current(0))"
}
// f.seek(SeekFrom::Current(0))
