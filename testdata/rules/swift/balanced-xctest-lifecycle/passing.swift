final class FirstTests: XCTestCase {
    override func setUp() {
        super.setUp()
    }
    override func tearDown() {
        super.tearDown()
    }
}
final class SecondTests: XCTestCase {
    func testOne() {}
}
final class Helper {
    func setUp() {}
}
// override func setUp() {}
let text = "override func setUp() {}"
final class ThirdTests: XCTestCase {
    override func setUp() {}
    override func setUpWithError() throws {}
    override func tearDown() {}
}
