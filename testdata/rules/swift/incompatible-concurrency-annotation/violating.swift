@MainActor public struct Screen {}

public func run(_ block: @Sendable () -> Void) {}

public func send<T>(_ value: T) where T: Sendable {}
public struct Outer {
    public func run(_ body: @Sendable () -> Void) {}
}
extension Elsewhere {
    public func walk(_ body: @Sendable () -> Void) {}
}

@_Concurrency.MainActor public struct Qualified {}
