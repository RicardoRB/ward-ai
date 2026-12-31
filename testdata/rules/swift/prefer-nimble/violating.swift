XCTAssertEqual(value, 1)
XCTAssert(ready)
XCTAssertThrowsError(try load())
