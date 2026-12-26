pub fn consume(text: String) -> usize {
    text.len()
}

pub fn used_after(name: String) -> usize {
    let copy = consume(name.clone());
    copy + name.len()
}

pub fn in_a_loop(name: String) -> usize {
    let mut total = 0;
    for _ in 0..3 {
        total += consume(name.clone());
    }
    total
}

pub fn borrowed(name: &String) -> usize {
    consume(name.clone())
}

pub fn copied(count: u32) -> u32 {
    count.clone()
}

pub fn captured(name: String) -> impl Fn() -> usize {
    move || consume(name.clone())
}

pub fn through_a_macro(name: String) -> String {
    format!("{}{}", name.clone(), name)
}

pub fn a_reference_lives(name: String) -> usize {
    let view = &name;
    let owned = consume(name.clone());
    owned + view.len()
}

pub fn named_in_a_format(name: String) -> String {
    let copy = name.clone();
    format!("{copy}{name}")
}

pub fn mutably_borrowed(text: &str) -> Option<&str> {
    let words = text.split_whitespace();
    words.clone().find(|word| word.len() > 2)
}

pub fn branch_then_use(label: String, flag: bool) -> usize {
    let first = if flag { consume(label.clone()) } else { 0 };
    first + label.len()
}
