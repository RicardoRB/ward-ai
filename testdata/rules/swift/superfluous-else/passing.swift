func check(_ x: Int) -> Int {
    if x > 1 {
        return 1
    }
    print("small")
    if x > 5 {
        print("five")
    } else {
        print("less")
    }
    if x > 6 {
        print("six")
    } else if x > 7 {
        return 7
    } else {
        print("rest")
    }
    // if x > 1 { return 1 } else { print("small") }
    let text = "if x > 1 { return 1 } else { print(1) }"
    return 0
}
func pick() throws -> Int {
    if #unavailable(iOS 13) { return 0 } else { newWay() }
    let v = if flag { throw Failure() } else { 2 }
    return v
}
func implicit() throws -> Int {
    if flag { throw Failure() } else { 2 }
}
var chosen: Int {
    if flag { throw Failure() } else { 2 }
}
func choose() {
    if a { b() } else { c() }
    if a { b() } else if d { return } else { e() }
}

func chained(a: Bool, b: Bool) throws -> Int {
    if a { throw Failure() } else if b { 1 } else { 2 }
}
