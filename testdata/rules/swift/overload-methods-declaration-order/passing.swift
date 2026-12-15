struct Math {
    func add(_ a: Int) -> Int { a }
    func add(_ a: Int, _ b: Int) -> Int { a + b }
    func sub(_ a: Int) -> Int { a }
}
final class Socket {
    func close() {}
    func send(_ a: Int) {}
    struct Event {
        func close() {}
    }
    enum Kind {
        func send(_ a: Int) {}
    }
    func receive() {}
}
