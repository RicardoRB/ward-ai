use std::path::PathBuf;

pub fn copies(name: &String, list: &Vec<u8>, path: &PathBuf) -> (String, Vec<u8>, PathBuf) {
    (name.to_owned(), list.to_vec(), path.to_path_buf())
}

pub fn pair_again(pair: &(String, u8)) -> (String, u8) {
    pair.to_owned()
}

pub fn list_again(list: &[String; 2]) -> [String; 2] {
    list.to_owned()
}
