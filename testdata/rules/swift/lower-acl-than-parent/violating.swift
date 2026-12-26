private struct Hidden {
    public var visible = 1
    internal func run() {}
}

fileprivate class Local {
    open func work() {}
}
nonisolated private struct Secret {
    public var shown = 1
}
