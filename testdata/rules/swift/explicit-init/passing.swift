let first = Point(x: 1, y: 2)
let text = "Point.init(x: 1)"
// Point.init(x: 1)
class Child: Base {
    override init() {
        super.init()
    }
    convenience init(value: Int) {
        self.init()
    }
}

let converted = [1, 2].map(String.init)

func build(_ type: Decodable.Type, node: Node, decoder: Decoder) throws {
    _ = try type.init(from: decoder)
    _ = try node.element.init(from: decoder)
}
let made = [String.self].map { $0.init(1) }
func build(_ kind: Thing.Type) { _ = kind.init() }
let first = classes[0].init()
let same = type(of: thing).init()
let other = makeType().init()
let held = store.kind.init(1)
let zero: Point = .init()
