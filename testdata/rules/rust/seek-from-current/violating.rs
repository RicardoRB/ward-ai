use std::io::{Seek, SeekFrom};

fn position(file: &mut std::fs::File) -> u64 {
    file.seek(SeekFrom::Current(0)).unwrap()
}

fn position_path(file: &mut std::fs::File) -> u64 {
    file.seek(std::io::SeekFrom::Current(0)).unwrap()
}
