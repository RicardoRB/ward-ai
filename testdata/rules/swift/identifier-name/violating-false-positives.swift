func ~= (x: Int, rhs: Int) -> Bool { true }
extension Bindy where State: Observed {
    static func set(_ k: Int) -> Self {
        #if DEBUG
            _ = 1
        #endif
        fatalError()
    }
}
