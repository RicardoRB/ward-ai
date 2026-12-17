struct Counter {
    static let shared = Self()
    var step = 1
    var fallback = Counter.shared

    func doubled() -> Self { Self(step: step * 2) }

    struct Inner {
        func again() -> Counter { Counter() }
    }
}

struct Box<T> {
    static func make() -> Box<Int> { Box<Int>() }
}

class Node {
    static func make() -> Node { Node() }
}

let outside = Counter.shared
let text = "Counter.shared"
// Counter.shared
