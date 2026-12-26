func run() {}
class Box {
    init() {}
    deinit {}
}
func check(flag: Bool) {
    let callback = { }
    let other = { value in }
}
func typed() {
    let first = { (value: Int) in }
    let mixed = { (_: Int, name: String) in }
    let named = { _, name in }
}
final class Owner {
    @objc deinit {}
}
final class Legacy {
    @available(*, deprecated) deinit {
    }
}
final class Plain {
    nonisolated init() {}
    nonisolated func run() {}
}
