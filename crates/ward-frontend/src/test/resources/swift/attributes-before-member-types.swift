struct Editor {
    @FocusState<Int?>.Binding var focus: Int?
    @FocusState<Int?> var other: Int?
    @Scope.Box<Int>.Entry<String>(1) var nested: Int
    @Box<Int>(1) var plain: Int
}

let handler = unsafeBitCast(raw, to: (@Sendable (Int) -> Void).self)
let start = (@Sendable () async throws -> Void).self
let action = (@convention(c) () -> Void).self
let optional = (@MainActor @Sendable (Int) -> Void)?.self
