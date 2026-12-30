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

// The `seek` of a `futures` stream takes its own `SeekFrom`, and `rewind` is not on the trait in scope.
mod streams {
    use futures_io::SeekFrom;
    use futures_util::AsyncSeekExt;

    pub async fn restart<S: AsyncSeekExt + Unpin>(stream: &mut S) {
        let _ = stream.seek(SeekFrom::Start(0)).await;
    }
}
