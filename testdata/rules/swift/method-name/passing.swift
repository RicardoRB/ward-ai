func build() {}
struct Sales {
    static func == (lhs: Sales, rhs: Sales) -> Bool { true }
}
struct Options {
    static func `protocol`(_ name: String) -> Options { Options() }
}
class Canvas: Base {
    override func Draw_rect() {}
    public override class func Make_it() {}
}
