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

pub fn annotated_needed(owned: String, raw: Box<str>) -> usize {
    let text = &*owned;
    let held: &String = &owned;
    let from_box: &str = &raw;
    let wider: &dyn std::fmt::Debug = &*owned;
    text.len() + held.len() + from_box.len() + format!("{wider:?}").len()
}

pub fn receiver_needed(text: &String, shared: &std::rc::Rc<String>) -> usize {
    let copy: String = (*text).clone();
    let kept: String = (**shared).clone();
    (**shared).len() + copy.len() + kept.len() + text.len()
}
