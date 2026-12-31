func run() {
    perform(delay: 1, completion: { print("done") })
    items.forEach({ print($0) })
    queue.async(execute: { print("x") })
}
func wait() {
    queue.async(execute: { print("y") })
    items.forEach({ print($0) })
}
func chain() {
    items
        .filter { $0 > 1 }
        .map({ $0 * 2 })
    items
        .sorted()
        .forEach({ print($0) })
}
canary.map({ $0 })
for item in items { item.map({ $0 }) }
