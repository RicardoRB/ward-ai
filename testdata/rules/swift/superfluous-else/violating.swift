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
