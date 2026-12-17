fn has(x: char, text: &str) -> bool {
    let other = text.chars().any(|c| c == x);
    let both = "abc".chars().any(|c| c == x || c == 'z');
    let digits = "abc".chars().any(|c| c.is_ascii_digit());
    let different = "abc".chars().any(|c| x == 'a');
    let contained = "abc".contains(x);
    let quoted = "\"abc\".chars().any(|c| c == x)";
    // "abc".chars().any(|c| c == x)
    other && both && digits && different && contained && quoted.is_empty()
}
