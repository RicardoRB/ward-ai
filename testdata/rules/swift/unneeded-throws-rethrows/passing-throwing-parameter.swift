func run(_ body: () async throws -> Void) {}
func third(_ body: () throws -> Int) -> Int { 1 }
func make() -> () throws -> Int { { 1 } }
