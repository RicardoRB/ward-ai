fn tails(text: &str) {
    for (i, c) in text.char_indices() {
        let rest = &text[i..];
        println!("{c} {rest}");
    }
}

fn counted(text: &str) {
    for (i, c) in text.chars().enumerate() {
        println!("{i} {c}");
    }
}

fn other_text(text: &str, other: &str) {
    for (i, _) in text.chars().enumerate() {
        let _ = &other[i..];
    }
}

fn notes() {
    let note = "for (i, c) in s.chars().enumerate() { &s[i..]; }";
    // for (i, c) in s.chars().enumerate() { &s[i..]; }
    let _ = note;
}
