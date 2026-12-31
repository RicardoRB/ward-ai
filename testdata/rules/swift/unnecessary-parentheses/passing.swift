func check(flag: Bool, other: Bool) {
    if flag { return }
    if (flag && other) || flag { return }
    let text = "if (flag) {"
    // if (flag) { }
    let sum = (1 + 2) * 3
}

func closures(values: [Int], total: Int) {
    if (values.contains { $0 > 0 }) {}
    if (make() { total }) {}
    while ({ false }()) {}
}

func grouped(a: Bool, b: Bool, p: Bool, q: Int, r: Int, mask: Int) {
    if (a && b) || a {}
    if p == (q <= r) {}
    if !(q >= r) {}
    if (mask & 1) != 0 {}
}
