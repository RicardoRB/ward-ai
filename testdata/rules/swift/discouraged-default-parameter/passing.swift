public func load(limit: Int = 10) {}
private func save(name: String = "a") {}
fileprivate func keep(count: Int = 2) {}
func plain(limit: Int) {}
func outer() {
    func inner(limit: Int = 3) {}
}
private struct Hidden {
    func run(times: Int = 4) {}
}
public extension Array {
    func take(count: Int = 1) {}
}
// func comment(limit: Int = 10) {}
let text = "func word(limit: Int = 10) {}"
