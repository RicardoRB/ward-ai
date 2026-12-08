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
