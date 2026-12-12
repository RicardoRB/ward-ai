fn count(names: &[String]) -> usize {
    names.len()
}

fn grow(names: &mut Vec<String>, text: &mut String) {
    names.push(text.clone());
}

fn borrow_text(text: &str, path: &Path, owned: Vec<u8>) -> usize {
    let note = "fn f(x: &Vec<u8>, y: &String)";
    // fn f(x: &Vec<u8>, y: &String)
    text.len() + path.as_os_str().len() + owned.len() + note.len()
}

struct Table;

impl Clone for Table {
    fn clone(&self) -> Self {
        Table
    }
}

impl PartialEq<Vec<u8>> for Table {
    fn eq(&self, other: &Vec<u8>) -> bool {
        other.is_empty()
    }
}
