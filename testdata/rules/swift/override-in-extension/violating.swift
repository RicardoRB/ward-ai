class Base {}
extension Base {
    override func describe() -> String { "" }
}
extension Outer {
    class Badge: UIView {
        override func layoutSubviews() {}
    }
    override func describe() -> String { "" }
}
@objc extension Card {
    override func layoutSubviews() {}
}
