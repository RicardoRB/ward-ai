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
