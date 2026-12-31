class ParserTests {
    func testParses() {}
    private func helper() {}
}

final class T: XCTestCase {
    private func testURL() -> URL { URL(fileURLWithPath: "/") }
    private func testProps(project: P) {}
}
// private func testParses() {}
let ward1032_0 = "private func testParses() {}"
@objc private class Hidden: XCTestCase {
    @objc private func testOne() {}
}
class Exposed: XCTestCase {
    @objc private func testTwo() {}
}
struct Value {
    private func testValue() {}
}
final class Standalone {
    private func testValue() {}
}
private func testHelper() {}
