use std::path::Path;

fn takes(text: &str) -> usize {
    text.len()
}

fn takes_string(text: &String) -> usize {
    text.len()
}

fn generic<T: AsRef<str> + ?Sized>(text: &T) -> usize {
    text.as_ref().len()
}

fn open(path: &impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}

pub fn run(owned: String, borrowed: &String, raw: *const str, boxed: Box<String>) -> usize {
    let held: &str = &owned;
    takes(&owned) + takes(borrowed) + takes(&boxed) + takes_string(&boxed) + generic(&*owned) + held.len()
        + unsafe { takes(&*raw) }
}

pub fn exists(path: Box<String>) -> bool {
    open(&*path)
}
