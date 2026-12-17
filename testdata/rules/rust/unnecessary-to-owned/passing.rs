use std::path::Path;

fn takes(text: &str) -> usize {
    text.len()
}

fn takes_string(text: &String) -> usize {
    text.len()
}

fn generic<T: AsRef<str>>(text: T) -> usize {
    text.as_ref().len()
}

pub fn direct(name: &str) -> usize {
    takes(name)
}

pub fn owner_needed(name: &str) -> usize {
    takes_string(&name.to_string())
}

pub fn number() -> usize {
    takes(&42.to_string())
}

pub fn kept(name: &str) -> usize {
    let owned = name.to_string();
    takes(&owned)
}

pub fn generic_argument(name: &str) -> usize {
    generic(&name.to_string())
}

pub fn same_type(path: &Path) -> bool {
    path.exists()
}

pub fn unknown(name: &Missing) -> usize {
    takes(&name.to_string())
}
