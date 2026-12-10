/// Documented.
public func a() {}
/** Documented in a block. */
public func b() {}
/// Documented.
public class C {
    /// Documented.
    public func f() {}
    var internalProperty = 1
    func internalMethod() {}
    deinit {}
    override public var description: String { "" }
    private func hidden() {}
    /// Documented.
    public func local() {
        func inner() {}
        let closure = { value in value }
    }
}
public extension C {}
enum Hidden {
    case a
}
struct Internal {
    func notExposed() {}
}
/// Documented.
public struct S: Equatable {
    public let inheritedBody = 1
}
/// Documented.
public protocol P {
    /// Documented.
    func f()
}
extension C {
    func internalInExtension() {}
}
