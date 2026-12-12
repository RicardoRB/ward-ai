struct Counter {
    static let shared = Counter()
    var step = 1

    func doubled() -> Counter {
        return Counter(step: step * 2)
    }

    static func make() -> Counter { Counter.shared }
}

final class Session {
    static func open() -> Session { Session() }
}

enum Mode {
    case fast
    static var standard: Mode { Mode.fast }
}
