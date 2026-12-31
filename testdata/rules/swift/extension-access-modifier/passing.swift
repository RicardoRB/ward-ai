public extension Panel {
    func refresh() {}
}

extension Panel {
    public func clear() {}
    func reset() {}
}

extension Panel {
    public func open() {}
    internal func close() {}
}

extension Panel {
    func inspect() {}
}

let text = "extension Other { public func hidden() {} }"
// extension Other { public func commented() {} }
extension Lamp: Glowing {
    public var glow: Int { 1 }
}
extension Lamp {
    open var glow: Int { 1 }
}
extension Lamp {
    private var on: Bool { true }
    private var off: Bool { false }
}
