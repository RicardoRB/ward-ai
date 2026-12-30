struct Config {
    var name = ""
    internal(set) var level = 0
    public func run() {}
}
internal import Foundation
// internal struct Config {}
let text = "internal struct Config {}"
public extension Box {
    internal func hidden() {}
    internal struct Inner {}
}
package extension Box {
    internal var size: Int { 0 }
}
private extension Box {
    internal func shared() {}
}
fileprivate extension Box {
    internal func local() {}
}
