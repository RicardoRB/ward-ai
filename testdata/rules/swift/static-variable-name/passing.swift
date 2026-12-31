class Cache {
    static var count = 0
}
class Hidden {
    static var _internalKey = 0
}
class Theme: Base {
    override class var URL: String { "" }
    public override static var Default: Int { 0 }
    static let Fixed = 1
    static var `default` = Theme()
}
// static var Legacy was removed
let note = "static var Name"
let block = """
    class var Other
    """
protocol Sized {
    static var size: Int { get }
}
