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
