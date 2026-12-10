@available(*, deprecated)
func run(_ body: () async throws -> Void) async {}
@available(*, deprecated, message: "use run")
public func third(_ body: () throws -> Int) -> Int { 1 }
@Test func b(_ body: () throws -> Int) async { print(1) }
@MainActor func c(_ body: () throws -> Int) { print(1) }
