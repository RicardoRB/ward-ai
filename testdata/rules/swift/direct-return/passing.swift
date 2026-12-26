func make() -> Int {
    let result = compute()
    print(result)
    return result
}
func other() -> Int {
    let a = compute()
    return a + 1
}
func named() -> Int {
    let a = compute()
    return a + b
}
// let result = compute(); return result
let text = "let result = compute(); return result"
