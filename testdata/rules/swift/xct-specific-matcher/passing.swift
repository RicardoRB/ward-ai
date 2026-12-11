func testIt() {
    XCTAssertTrue(flag)
    XCTAssertEqual(value, 3)
    XCTAssertNil(value)
    let text = "XCTAssertEqual(flag, true)"
    // XCTAssertEqual(flag, true)
}
func testOptional() {
    XCTAssertEqual(response?.result.isSuccess, true)
    XCTAssertEqual(false, manager?.isReachable)
    XCTAssertNotEqual(error?.isCancelled, false)
}
