func spaced() {}
func other() {}
public func == (lhs: A, rhs: A) -> Bool { true }
struct S: Equatable { static func == (l: S, r: S) -> Bool { true } }
prefix func ! (x: S) -> S { x }
func <=> (l: S, r: S) -> Bool { true }
