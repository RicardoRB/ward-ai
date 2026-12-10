struct Vec {
    static func +(lhs: Vec, rhs: Vec) -> Vec { lhs }
}
func add(a: Int) -> Int { a }
infix operator <>
public struct Box {
    public static func == (lhs: Box, rhs: Box) -> Bool { true }
}
extension Box {
    public static func < (lhs: Box, rhs: Box) -> Bool { true }
}
public func visible(a: Int) -> Int { a }
