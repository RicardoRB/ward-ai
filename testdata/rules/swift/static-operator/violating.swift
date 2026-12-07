func +(lhs: Int, rhs: Int) -> Int { lhs }
public func == (lhs: A, rhs: A) -> Bool { true }
prefix func - (value: A) -> A { value }
postfix func ++ (value: inout A) -> A { value }
@inlinable public func < <T: Comparable>(lhs: Box<T>, rhs: Box<T>) -> Bool { true }
