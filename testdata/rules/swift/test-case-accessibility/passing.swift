import XCTest

final class ParserTests: XCTestCase {
    private var subject = Parser()
    fileprivate let sample = "x"

    override func setUp() {
        super.setUp()
    }

    private func makeInput() -> String {
        return sample
    }

    func testParses() {
        func local() {}
        XCTAssertNotNil(subject.parse(makeInput()))
    }
}

final class Helper {
    var value = 1
    func run() {}
}

// var subject = Parser() in a comment
let note = "var subject = Parser()"

class BaseTestCase: XCTestCase {
    let timeout = 10
    func url(forResource name: String) -> String { name }
}
