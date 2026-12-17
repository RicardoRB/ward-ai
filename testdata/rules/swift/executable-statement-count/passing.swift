func calm() {
    print(1)
    print(2)
}
func outer() {
    let inner = { print(1); print(2); print(3); print(4) }
    inner()
}
// print(1) print(2) print(3)
