func check(flag: Bool) {
    if (flag) {
        print(flag)
    }
}

func closures(values: [Int], flag: Bool) {
    if (values.contains(where: { $0 > 0 })) {}
    while (check(values.map { $0 })) {}
    guard (flag) else { return }
    switch (flag) {
    default: break
    }
}

func pick(table: [Bool: Int]) {
    if (table[{ true }()] == 1) {}
}
