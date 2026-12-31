class Point {
    var x = 0
    func move(x: Int) {
        print(x)
    }
}

final class Panel {
    var title: String?
    var count = 0

    func show(count: Int) {
        if let title = other.title { print(title) }
        let count = 2
        print(count)
    }
}

struct Registry {
    static let limit = 10
    static var shared = 0
    var size = 0

    static func clamp(limit: Int) -> Int { limit }

    class func reset() {
        let shared = 1
        print(shared)
    }

    func grow(size: Int) {
        print(size)
    }
}
