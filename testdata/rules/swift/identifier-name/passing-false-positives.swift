protocol Observed {}
struct Action<Root> { var key: Int }
extension Action {
    static func ~= <Value>(
        key: Int,
        other: Self
    ) -> Bool where Root: Observed {
        key == other.key
    }
}
struct Holder: Equatable {
    static func == (lhs: Self, rhs: Self) -> Bool {
        Thread.sleep(forTimeInterval: 0.1)
        return true
    }
}
protocol Bindy { associatedtype State }
extension Bindy where State: Observed {
    fileprivate static func set<Value: Equatable>(
        _ key: Int,
        flag: (@MainActor @Sendable () -> Bool)?
    ) -> Self {
        #if DEBUG
            if let flag { _ = flag }
        #endif
        fatalError()
    }
}
