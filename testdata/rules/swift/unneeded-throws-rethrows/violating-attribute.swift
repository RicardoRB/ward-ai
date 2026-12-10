@available(*, deprecated)
func f() throws -> Int { 1 }
@available(*, deprecated)
func g(_ body: () throws -> Int) throws -> Int { 1 }
@Test func b() async throws { print(1) }
@MainActor func c() throws { print(1) }
@MainActor @discardableResult func d() throws -> Int { 1 }
