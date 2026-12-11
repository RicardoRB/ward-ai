func check(a: Bool, b: Bool, c: Bool) {
    if a && b { return }
    guard a && b && c else { return }
    while a && b { break }
}
