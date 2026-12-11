func isBig(_ n: Int) -> Bool {
    return n > 10
}
func other(_ n: Int) -> Bool {
    if n > 10 {
        return true
    }
    return false
}
func mixed(_ n: Int) -> Int {
    if n > 10 { return 1 } else { return 2 }
}
// if n > 10 { return true } else { return false }
let text = "if n > 10 { return true } else { return false }"
