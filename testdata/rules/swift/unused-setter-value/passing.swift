var aValue: String {
    get {
        return Persister.shared.aValue
    }
    set {
        Persister.shared.aValue = newValue
    }
}
var bValue: String {
    get {
        return Persister.shared.aValue
    }
    set(value) {
        Persister.shared.aValue = value
    }
}
var cached: Int {
    get { 1 }
    set(v) { _ = v }
}
cache.set { }
struct Removed {
    @available(*, unavailable)
    var gone: Int {
        get { fatalError("Unavailable") }
        set { fatalError("Unavailable") }
    }
}
protocol Titled {
    var title: String { get set }
    static var limit: Int { get set }
}
protocol Captioned: Titled {}
extension Titled {
    var title: String {
        get { "" }
        set {}
    }
}
struct Label: Captioned {
    var title: String {
        get { "" }
        set(text) {}
    }
    static var limit: Int {
        get { 0 }
        set {}
    }
}
class Base: Titled {}
final class Leaf: Base {
    var title: String {
        get { "" }
        set {}
    }
}
struct Badge {}
extension Badge: Titled {
    static var limit: Int {
        get { 0 }
        set {
            // nothing to store
        }
    }
}
protocol Renamed {}
extension Renamed where Self: Titled {
    var title: String {
        get { "" }
        set {}
    }
}
class Gauge: Meter {
    override var level: Int {
        get { 1 }
        set {}
    }
    @available(*, unavailable) override public var mark: Int {
        get {
            var total = 0
            return total
        }
        set {}
    }
}
