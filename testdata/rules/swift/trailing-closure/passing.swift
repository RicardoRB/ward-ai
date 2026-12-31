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
for item in list.filter({ $0.ok }) {}
for item in items where item.all({ $0 }) {}
guard list.contains(where: { $0 }) else { return }
if ready {} else if list.contains(where: { $0 }) {}
switch list.map({ $0 }) { default: break }
run(first: { a }, second: { b })
if list.contains(where: { $0 }) {}
while list.contains(where: { $0 }) {}
run(block: { a }, count: 1)
let now = { 1 }()
