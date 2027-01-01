let enabled: Bool? = nil
class Child: Base {
    override var flag: Bool? { nil }
    override var other: Bool? {
        print(1)
        return nil
    }
    var observed: Bool? { didSet {} }
}
