@available(*, deprecated)
func run(_ body: () async throws -> Void) async {}
@available(*, deprecated, message: "use run")
public func third(_ body: () throws -> Int) -> Int { 1 }
