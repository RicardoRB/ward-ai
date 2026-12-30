func check(_ x: Int) -> Int {
    if x > 1 {
        return 1
    } else {
        print("small")
    }
    return 0
}
func other(_ x: Int) throws {
    if x > 1 { throw Failure.big } else { print("ok") }
}
func state() {
    if flag { return } else { other() }
}
func counted() -> Int {
    log()
    if flag { return 1 } else { other() }
    return 2
}
