struct Math {
    func add(_ a: Int) -> Int { a }
    func sub(_ a: Int) -> Int { a }
    func add(_ a: Int, _ b: Int) -> Int { a + b }
}
final class Pipe {
    func read() {}
    struct Chunk {
        func write() {}
    }
    func write() {}
    func read(_ a: Int) {}
}
