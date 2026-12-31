let first = Point.init(x: 1, y: 2)
let second = String.init(7)
let text = String.init(1)
let set = Set<Int>.init()
let nested = Outer.Inner.init()
let list = [Int].init()
func copy() { _ = Self.init() }
let meta = Thing.self.init()

func built() {
    let a = Swift.Array<Int>.init(repeating: 0, count: 2)
}
