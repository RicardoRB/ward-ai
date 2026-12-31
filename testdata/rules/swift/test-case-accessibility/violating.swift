import XCTest

final class ParserTests: XCTestCase {
    var subject = Parser()
    let sample = "x"

    func makeInput() -> String {
        return sample
    }

    func testParses() {
        XCTAssertNotNil(subject.parse(makeInput()))
    }
}
final class CountedTests: XCTestCase {
    var allTests = 1
    static let everyTest = allTests
    func testA() {}
}
