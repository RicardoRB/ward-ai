fn tails(text: &str) {
    for (i, c) in text.chars().enumerate() {
        let rest = &text[i..];
        println!("{c} {rest}");
    }
}

fn splits(text: &str) {
    for (index, _) in text.chars().enumerate() {
        let (left, right) = text.split_at(index);
        println!("{left}{right}");
    }
}
