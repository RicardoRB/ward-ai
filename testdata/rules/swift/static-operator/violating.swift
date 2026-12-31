func +(lhs: Int, rhs: Int) -> Int { lhs }
public func == (lhs: A, rhs: A) -> Bool { true }
prefix func - (value: A) -> A { value }
postfix func ++ (value: inout A) -> A { value }
@inlinable public func < <T: Comparable>(lhs: Box<T>, rhs: Box<T>) -> Bool { true }
func + (a: Money, b: Money) -> Money { a }
func ~= (matcher: (Int) -> Bool, value: Int) -> Bool { matcher(value) }
func <+> <T: Numeric>(a: T, b: T) -> T { a }
func <-> <T>(a: T, b: T) -> T where T: Numeric { a }
func <*> <T>(a: [T], b: (T) -> T) -> [T] { a }
func ?! (a: (Int, Int)?, b: (Int, Int)) -> (Int, Int) { a ?? b }
