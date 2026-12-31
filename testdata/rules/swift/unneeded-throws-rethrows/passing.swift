func parse() throws -> Int {
    try load()
    return 1
}
func plain() -> Int { 1 }
// func parse() throws -> Int {
let ward1032_0 = "func parse() throws -> Int {"
/*
func parse() throws -> Int {
    return 1
}
*/
let ward1032Block = """
func parse() throws -> Int {
    return 1
}
"""
open class Loader {
    open func prepare() throws {}
    public func start() throws {}
}
final class Cached: Loader {
    override func start() throws {
        throw LoadError()
    }
}
func wait(_ items: AsyncStream<Int>) async throws {
    for try await item in items { print(item) }
}
var size: Int {
    get throws { 1 }
}
