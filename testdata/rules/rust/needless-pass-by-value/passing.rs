struct Report {
    title: String,
}

fn consumed(report: Report) -> String {
    report.title
}

fn forwarded(names: Vec<String>) -> usize {
    count_all(names)
}

fn count_all(names: Vec<String>) -> usize {
    names.into_iter().count()
}

fn copied(value: u32) -> u32 {
    value + 1
}

fn optional(value: Option<String>) -> bool {
    value.is_some()
}

fn shared_pointer(value: std::rc::Rc<String>) -> usize {
    value.len()
}

fn mutated(mut names: Vec<String>) -> usize {
    names.push(String::new());
    names.len()
}

fn pushed(names: Vec<String>) -> usize {
    let mut all = Vec::new();
    all.extend(names);
    all.len()
}

fn stored(report: Report) -> Vec<Report> {
    vec![report]
}

fn printed(text: String) {
    println!("{text}");
}

pub fn exported(names: Vec<String>) -> usize {
    names.len()
}

fn generic<T: AsRef<str>>(value: T) -> usize {
    value.as_ref().len()
}

fn in_closure(text: String) -> impl Fn() -> usize {
    move || text.len()
}

fn unused(_names: Vec<String>) {}
