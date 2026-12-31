func parse() throws -> Int {
    return 1
}
class Root {
    func prepare() throws {}
    func start() throws {}
}
class Other: Unrelated {
    override func start() throws {
        throw LoadError()
    }
}
final class Leaf {
    public func close() throws {}
}
class Base {
    func run<T>(_ value: T) throws {}
}
final class Derived: Base {
    override func stop() throws { throw LoadError() }
}
