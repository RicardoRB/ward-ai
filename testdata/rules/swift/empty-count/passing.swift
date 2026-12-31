func check(items: [Int]) {
    if items.isEmpty { return }
    if items.count == 1 { return }
    if items.count > 1 { return }
    let text = "items.count == 0"
    // items.count == 0
}
func other(items: [Int], count: Int) {
    if items.count == 0x1 { return }
    if items.discount == 0 { return }
    if count == 0 { return }
}
let rule = #Rule(event) { $0.donations.count == 0 }
let other = #Rule {
    $0.donations.count == 0
}
