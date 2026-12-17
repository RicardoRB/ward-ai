func check(flag: Bool, other: Bool) {
    if flag { return }
    if flag == other { return }
    if flag && other { return }
    let text = "flag == true"
    // flag == true
}
func check(flag: Bool?, other: Bool?, list: [Int]?) {
    if flag?.description == true { return }
    if other?.isEmpty == false { return }
    if list?.contains(1) == true { return }
    if (flag?.description) == true { return }
}
func check(a: Bool?, b: Bool?) {
    if a == nil || b?.description == true { return }
}
