func testIt() {
    XCTAssertEqual(flag, true)
    XCTAssertNotEqual(flag, false)
    XCTAssertEqual(value, nil)
    XCTAssertEqual(true, flag)
}
struct Plain {
    var verbose: Bool
    var maybe: Bool?
}
func testDeclaredPlain(options: Plain) {
    XCTAssertEqual(options.verbose, false)
    XCTAssertEqual(options.maybe, nil)
    XCTAssertEqual(options.verbose(), true)
}
