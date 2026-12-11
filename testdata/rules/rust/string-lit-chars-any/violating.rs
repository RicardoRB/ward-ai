fn has(x: char) -> bool {
    "abc".chars().any(|c| c == x) || "xyz".chars().any(|c| x == c)
}
