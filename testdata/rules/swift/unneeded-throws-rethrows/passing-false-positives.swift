class BaseTests: XCTestCase {
    override func setUp() async throws {
        self.continueAfterFailure = false
    }
}
protocol Expander {
    static func expand(_ x: Int) throws -> [Int]
}
enum Plain: Expander {
    static func expand(_ x: Int) throws -> [Int] {
        return [x]
    }
}
