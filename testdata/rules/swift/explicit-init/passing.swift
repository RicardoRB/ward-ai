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
