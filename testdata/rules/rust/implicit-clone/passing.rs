use std::path::{Path, PathBuf};

pub fn copies(name: &str, slice: &[u8], path: &Path, owned: &String) -> (String, Vec<u8>, PathBuf, String) {
    (name.to_owned(), slice.to_vec(), path.to_path_buf(), owned.clone())
}

pub fn generic<T: Clone>(value: &T) -> T {
    value.to_owned()
}

#[derive(Clone)]
struct Mine;

impl Mine {
    fn to_owned(&self) -> Mine {
        Mine
    }
}

pub fn own(mine: &Mine) -> Mine {
    mine.to_owned()
}

pub fn number(value: &u32) -> u32 {
    value.to_owned()
}
