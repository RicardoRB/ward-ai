func check(flag: Bool) {
    if (flag) { return }
    while (flag) { break }
    guard (flag) else { return }
}

func closures(values: [Int]) {
    if (values.contains(where: { $0 > 0 })) {}
}

func pick(table: [Bool: Int]) {
    if (table[{ true }()] == 1) {}
}
