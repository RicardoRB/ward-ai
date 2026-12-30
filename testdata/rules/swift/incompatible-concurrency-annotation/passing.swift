@preconcurrency @MainActor public struct Screen {}

private func hidden(_ block: @Sendable () -> Void) {}

public struct Value: Sendable {}

public func plain(_ block: () -> Void) {}

@MyActor public enum Mode { case a }

@MainActor struct Internal {}

// @MainActor public struct Late {}
let note = "@MainActor public struct Late {}"
struct Inner {
    public func run(_ body: @Sendable () -> Void) {}
}
private struct Hidden {
    public func run(_ body: @Sendable () -> Void) {}
}
internal extension Inner {
    public func walk(_ body: @Sendable () -> Void) {}
}
@DatabaseActor public struct Store {}
public func same<T: Equatable>(_ a: T, _ b: T) -> Bool { a == b }
@preconcurrency @MainActor public protocol Screen {}
@preconcurrency public func run(_ body: @Sendable () -> Void) {}

@_Concurrency.preconcurrency @_Concurrency.MainActor public struct Panel {}
