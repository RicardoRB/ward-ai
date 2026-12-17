@preconcurrency @MainActor public struct Screen {}

private func hidden(_ block: @Sendable () -> Void) {}

public struct Value: Sendable {}

public func plain(_ block: () -> Void) {}

@MyActor public enum Mode { case a }

@MainActor struct Internal {}

// @MainActor public struct Late {}
let note = "@MainActor public struct Late {}"
