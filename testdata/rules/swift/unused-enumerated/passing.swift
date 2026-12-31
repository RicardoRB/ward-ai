for (index, item) in items.enumerated() {
    print(index, item)
}
// for (_, item) in items.enumerated() {
let ward1032_0 = "for (_, item) in items.enumerated() {"
for var (index, item) in items.enumerated() {
    item += index
}
for (_, x) in queue.enumerated().filter({ $0.offset % 2 == 0 }) {}
for (_, x) in queue.enumerated().sorted(by: { $0.offset > $1.offset }) {}
for (i, _) in queue.enumerated().filter({ $0.element.ok }) {}
for (_, x) in queue.enumerated().filter(isEven) {}
for (i, x) in queue.enumerated() {}
for pair in queue.enumerated() {}
for (i, (a, b)) in queue.enumerated() {}
let marks = queue.enumerated().map { $0.offset }
for (_, x) in queue.enumerated().filter({ $0.0 % 2 == 0 }) {}
for (_, x) in queue.enumerated().sorted(by: { a, b in a.0 > b.0 }) {}
for (_, x) in queue.enumerated().filter({ $0 % 2 == 0 && $1 != nil }) {}
for (_, x) in queue.enumerated().filter({ pair in keep(pair) }) {}
for (i, _) in queue.enumerated().filter({ $0.1.ok }) {}
