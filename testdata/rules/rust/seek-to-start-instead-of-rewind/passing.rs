use std::io::{Seek, SeekFrom};

fn reset(file: &mut std::fs::File) {
    file.rewind().unwrap();
}

fn skip(file: &mut std::fs::File) {
    file.seek(SeekFrom::Start(8)).unwrap();
}

fn text() -> &'static str {
    "f.seek(SeekFrom::Start(0))"
}
// f.seek(SeekFrom::Start(0))
