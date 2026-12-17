final class FirstTests: XCTestCase {
    override func setUp() {
        super.setUp()
    }
    func testOne() {}
}
final class SecondTests: XCTestCase {
    override func tearDownWithError() throws {
        try super.tearDownWithError()
    }
}
