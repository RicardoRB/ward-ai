func run() {
    perform(delay: 1) { print("done") }
    items.forEach { print($0) }
    animate(first: { print(1) }, second: { print(2) })
    if check(predicate: { $0 > 1 }) { print("x") }
    let pending = compute(value: 1)
    // items.forEach({ print($0) })
    let text = "items.forEach({ print($0) })"
}
