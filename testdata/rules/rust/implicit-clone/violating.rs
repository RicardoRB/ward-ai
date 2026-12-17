use std::path::PathBuf;

pub fn copies(name: &String, list: &Vec<u8>, path: &PathBuf) -> (String, Vec<u8>, PathBuf) {
    (name.to_owned(), list.to_vec(), path.to_path_buf())
}
