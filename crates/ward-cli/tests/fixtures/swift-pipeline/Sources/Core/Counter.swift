func helper() -> Int {
    return 1
}

struct Counter {
    private var count = 0
    mutating func reset() {
        count = 0
    }
}

protocol Drawable {
    func draw()
}

struct Canvas: Drawable {
    func draw() {}
}
