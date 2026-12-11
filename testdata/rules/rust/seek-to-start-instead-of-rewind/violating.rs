use std::io::{Seek, SeekFrom};

fn reset(file: &mut std::fs::File) {
    file.seek(SeekFrom::Start(0)).unwrap();
}

fn reset_path(file: &mut std::fs::File) {
    file.seek(std::io::SeekFrom::Start(0)).unwrap();
}
