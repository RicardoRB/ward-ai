@available(*, unavailable)
func notReady() {
    fatalError("later")
}
// func notReady() {
let ward1032_0 = "func notReady() {"
/*
func notReady() {
    fatalError("later")
}
*/
let ward1032Block = """
func notReady() {
    fatalError("later")
}
"""
func die(_ message: String) -> Never {
    fatalError(message)
}
func stop() -> Swift.Never { fatalError() }
@available(*, unavailable)
class Retired {
    func use() { fatalError() }
}
@available(*, unavailable, message: "gone")
extension Legacy {
    func use() { fatalError() }
}
func fallback(x: Int) -> Int {
    if x > 0 { return x }
    fatalError()
}
func report() -> Never {
    log("failed")
    fatalError()
}
