fn count(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut total = 0;
    while let Some(_) = chars.next() {
        total += 1;
    }
    total
}

fn mapped(text: &str) -> usize {
    let chars = text.chars().peekable();
    chars.map(char::len_utf8).sum()
}

fn looped(text: &str) {
    let chars = text.chars().peekable();
    for c in chars {
        let _ = c;
    }
}

fn looped_by_borrow(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    for _ in &mut chars {}
    for _ in chars.by_ref().take(2) {}
    chars.count()
}

fn gathered(text: &str) -> Vec<char> {
    let chars = text.chars().peekable();
    chars.clone().for_each(drop);
    chars.into_iter().collect()
}

fn stepped_in_a_closure(text: &str) {
    let mut chars = text.chars().peekable();
    let mut step = || chars.next();
    step();
}

fn asserted(xs: &[u32]) {
    let mut it = xs.iter().peekable();
    assert_eq!(it.next(), Some(&1));
    assert!(it.next().is_none());
}

fn formatted(text: &str) -> String {
    let mut chars = text.chars().peekable();
    format!("{:?} {other}", chars.next(), other = chars.count())
}

fn listed(text: &str) -> Vec<String> {
    let mut chars = text.chars().peekable();
    vec![format!("{:?}", chars.next()), String::from("chars")]
}

fn printed(text: &str) {
    let mut chars = text.chars().peekable();
    println!("{{chars}} {:?}", chars.next());
}
