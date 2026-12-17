func check(a: Bool, b: Bool, c: Bool) {
    if a, b { return }
    if a || b { return }
    if a || b && c { return }
    let both = a && b
    let text = "a && b"
    // if a && b {
}
