fn check(a: u32, b: u32) -> bool {
    let both = (a > 1) && (b < 2);
    let bits = (a & 1) | (b & 2);
    let mixed = a > 1 && b < 2;
    let note = "(a > 1) & (b < 2)";
    // (a > 1) & (b < 2)
    both || bits > 0 || mixed || note.is_empty()
}
