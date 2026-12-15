func run() {
    perform(delay: 1) { print("done") }
    items.forEach { print($0) }
    animate(first: { print(1) }, second: { print(2) })
    if check(predicate: { $0 > 1 }) { print("x") }
    let pending = compute(value: 1)
    // items.forEach({ print($0) })
    let text = "items.forEach({ print($0) })"
}
func combine() {
    publisher.sink(receiveCompletion: { _ in done() }) { value in print(value) }
    make(transform: { $0 }, bufferingPolicy: .unbounded) { event in print(event) }
}
func download() {
    session.download(.get, to: { _, _ in (url, []) })
    session.download(.get, to: { _, _ in (url, []) }).response { print($0) }
}
