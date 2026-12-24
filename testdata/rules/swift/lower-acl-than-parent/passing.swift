public struct Open {
    public var visible = 1
}

private struct Hidden {
    var plain = 1
    private func run() {}
    fileprivate var shared = 2
}

struct Implicit {
    public var visible = 1
}

// private struct S { public var x = 1 } in a comment
let note = "private struct S { public var x = 1 }"
nonisolated public struct Shown {
    public var shown = 1
}
