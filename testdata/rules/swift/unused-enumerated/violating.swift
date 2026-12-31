for (_, item) in items.enumerated() {
    print(item)
}
for var (_, item) in items.enumerated() {
    item += 1
}
for (_, x) in queue.enumerated().reversed() {}
for (_, x) in queue.map({ $0 }).enumerated() {}
for (i, _) in queue.enumerated().dropFirst(2) {}

func nestedEnumerated(a: [Int], b: [Int]) {
    for (_, x) in a.enumerated() { b.enumerated().forEach { print($0.offset, x) } }
}

func countedInside(xs: [Int]) {
    for (_, x) in xs.enumerated().dropFirst(xs.count { $0 > 1 }) { print(x) }
}

func orderedByElement(xs: [Int]) {
    for (_, x) in xs.enumerated().sorted(by: { $0.element < $1.element }) { print(x) }
}
