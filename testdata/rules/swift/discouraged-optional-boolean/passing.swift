let enabled: Bool = false
let names: [String]? = nil
// let enabled: Bool? = nil
let ward1032_0 = "let enabled: Bool? = nil"
let defaults = Config(flag: false)
var computed: Bool { true }
let list: [Bool] = []
class Child: Base {
    override var observed: Bool? {
        didSet {}
    }
    override var stored: Bool? {
        get { nil }
        set {}
    }
}
