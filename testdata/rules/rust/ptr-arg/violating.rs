fn count(names: &Vec<String>) -> usize {
    names.len()
}

fn shout(text: &String, path: &PathBuf) -> usize {
    text.len() + path.as_os_str().len()
}

struct Table;

impl Table {
    fn load(&self, rows: &'static Vec<u8>) -> usize {
        rows.len()
    }
}
