func check(items: [Int]) {
    if items.count == 0 { return }
    if items.count != 0 { return }
    if items.count > 0 { return }
}
func ruled(items: [Int]) {
    Rule(event) { items.count == 0 }
}
