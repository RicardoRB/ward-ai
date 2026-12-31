var aValue: String {
    get {
        return Persister.shared.aValue
    }
    set {
        Persister.shared.aValue = aValue
    }
}
var bValue: String {
    get {
        return Persister.shared.aValue
    }
    set(value) {
        Persister.shared.aValue = aValue
    }
}
protocol Named {
    var name: String { get set }
    var tag: String { get }
    static var count: Int { get set }
}
struct Tag: Named {
    var tag: String {
        get { "" }
        set {}
    }
    var other: String {
        get { "" }
        set {}
    }
    var name: String {
        get { "" }
        set { print("ignored") }
    }
    var count: Int {
        get { 0 }
        set {}
    }
}
struct Loose {
    var name: String {
        get { "" }
        set {}
    }
}
class Gauge: Meter {
    var level: Int {
        get { 1 }
        set {}
    }
    override func reset() {}
    var mark: Int {
        get { 1 }
        set {}
    }
}
