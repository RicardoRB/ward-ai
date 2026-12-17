func sign(_ x: Int) -> Int {
    if x > 0 { return 1 }
    return 0
}
func outer() -> Int {
    let inner = { (v: Int) -> Int in
        if v > 0 { return 1 }
        if v < 0 { return 2 }
        return 3
    }
    return inner(1)
}
// return 1 return 2 return 3
let text = "return 1 return 2 return 3"
