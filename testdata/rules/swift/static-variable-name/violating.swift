class Cache {
    static var Count = 0
}
class Theme: Base {
    override func draw() {}
    class var URL: String { "" }
    private static var Shared = 0
}
protocol Sized {
    static var Size: Int { get }
}
