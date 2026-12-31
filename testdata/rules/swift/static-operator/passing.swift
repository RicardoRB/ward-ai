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
// func +(lhs: Int, rhs: Int) -> Int { lhs }
let ward1032_0 = "func +(lhs: Int, rhs: Int) -> Int { lhs }"
/*
func +(lhs: Int, rhs: Int) -> Int { lhs }
public func == (lhs: A, rhs: A) -> Bool { true }
prefix func - (value: A) -> A { value }
postfix func ++ (value: inout A) -> A { value }
@inlinable public func < <T: Comparable>(lhs: Box<T>, rhs: Box<T>) -> Bool { true }
*/
let ward1032Block = """
func +(lhs: Int, rhs: Int) -> Int { lhs }
public func == (lhs: A, rhs: A) -> Bool { true }
prefix func - (value: A) -> A { value }
postfix func ++ (value: inout A) -> A { value }
@inlinable public func < <T: Comparable>(lhs: Box<T>, rhs: Box<T>) -> Bool { true }
"""

func == (l: (M, M), r: (M, M)) -> Bool { l.0 == r.0 }
func |> <A, B>(value: A, transform: (A) -> B) -> B { transform(value) }
func >>> (first: @escaping (Int) -> Int, second: (Int) -> Int) -> Int { second(first(1)) }
