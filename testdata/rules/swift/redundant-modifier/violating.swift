internal struct Config {
    internal var name = ""
    internal func run() {}
}
extension Config {
    internal func plain() {}
}
public extension Config {
    struct Inner {
        internal var size = 0
    }
}
