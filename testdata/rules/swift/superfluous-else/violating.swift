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

func nestedExit(a: Bool, b: Bool) -> Int {
    if a {
        if b { return 1 } else { log() }
        more()
    } else { log() }
    return 0
}
func nothing(a: Bool) -> Void {
    if a { return } else { log() }
}

func leavingChain(a: Bool, b: Bool) throws -> Int {
    if a { throw Failure() } else if b { return 1 } else { return 2 }
}
