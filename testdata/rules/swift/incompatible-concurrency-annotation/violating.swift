@MainActor public struct Screen {}

public func run(_ block: @Sendable () -> Void) {}

public func send<T>(_ value: T) where T: Sendable {}
