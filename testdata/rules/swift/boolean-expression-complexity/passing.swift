func ready(a: Bool, b: Bool, c: Bool, d: Bool) -> Bool {
    let sum = 1 + 2 + 3 + 4 + 5
    return a && b || c && d
}

// let x = a && b && c && d && e in a comment
let note = "a && b && c && d && e"
func exact(a: Bool, b: Bool, c: Bool, d: Bool) -> Bool {
    return a && b && c && d
}
