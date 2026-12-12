fn words(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut total = 0;
    while let Some(c) = chars.next() {
        if chars.peek() == Some(&' ') && c != ' ' {
            total += 1;
        }
    }
    total
}

fn handed_on(text: &str) -> usize {
    let chars = text.chars().peekable();
    consume(chars)
}

fn handed_back(text: &str) -> std::iter::Peekable<std::str::Chars<'_>> {
    let chars = text.chars().peekable();
    chars
}

fn notes() {
    let note = "let mut it = x.iter().peekable();";
    // let mut it = x.iter().peekable();
    let _ = note;
}
