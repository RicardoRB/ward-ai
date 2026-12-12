fn join(target: &mut String, other: &str, letters: &mut Vec<char>) {
    target.push_str(other);
    target.extend(other.chars().rev());
    target.extend(other.split(' '));
    letters.extend(other.bytes());
    let text = "target.extend(other.chars())";
    // target.extend(other.chars())
    target.push_str(text);
}
