func check(value: Int) {
    if value == 3 { return }
    if value != 0 { return }
    let sum = 1 + value
    let text = "3 == value"
    // 3 == value
}
func literals() {
    if 1 == 1 {}
    if nil != nil {}
}
func computed(a: Int, b: Int?, text: String) {
    if a + 1 == 2 {}
    if b ?? 0 == 2 {}
    if a & 1 == 1 {}
    if b == nil {}
    if text == "x" {}
}
