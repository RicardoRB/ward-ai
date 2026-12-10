public func a() {}
// regular comment
public func b() {}
/// Documented.
public class C {
    public static let i = 1
    public init(argument: String) {}
    public var j: Int { 1 }
    public subscript(index: Int) -> Int { index }
    public typealias Id = Int
}
/// Documented.
public enum E {
    case a
}
/// Documented.
public protocol P {
    var b: Int { get }
    func f()
}
/// Documented.
public extension P {
    func g() {}
}
open class O {}
public struct T: P {
    public func skipped() {}
}
struct Plain {
    public func exposed() {}
}
