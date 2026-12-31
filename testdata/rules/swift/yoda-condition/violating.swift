func check(value: Int) {
    if 3 == value { return }
    if 0 != value { return }
    if 10 < value { return }
    if nil == value { return }
}
func counted(items: [Int]) {
    if 3 > items.count { return }
}
