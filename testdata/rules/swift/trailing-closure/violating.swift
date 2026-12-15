func run() {
    perform(delay: 1, completion: { print("done") })
    items.forEach({ print($0) })
    queue.async(execute: { print("x") })
}
func wait() {
    queue.async(execute: { print("y") })
    items.forEach({ print($0) })
}
