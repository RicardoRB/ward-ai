class Point {
    var x = 0
    init(x: Int) {
        self.x = x
    }
    func move(by delta: Int) {
        x += delta
    }
}

public struct Box {
    public var rawValue: Int

    public init(rawValue: Int) {
        self.rawValue = rawValue
    }

    public convenience init?(rawValue: Int, label: String) {
        self.init(rawValue: rawValue)
    }
}

public struct Encoder {
    var encoder: Int

    public static var sorted: Encoder {
        let encoder = 1
        return Encoder(encoder: encoder)
    }

    static func make(_ encoder: Int) -> Encoder {
        Encoder(encoder: encoder)
    }
}

final class Page {
    var title: String?
    var items: [Int]?
    var owner: String?

    func show() {
        guard let title = title else { return }
        print(title)
        if let items = items { print(items) }
        if let owner { print(owner) }
        if var items = items { items.removeAll() }
    }

    func again() {
        guard let title = self.title else { return }
        print(title)
    }
}

public struct Help {
    public var shouldDisplay: Bool {
        get { true }
        set {}
    }

    @available(
        *, deprecated,
        message: "Use init(_:visibility:) instead."
    )
    public init(
        _ abstract: String = "",
        shouldDisplay: Bool
    ) {
        self.abstract = abstract
    }
}

struct Registry {
    static var shared = 0
    static let limit = 10

    func read(limit: Int) -> Int {
        let shared = limit
        return shared
    }

    var capacity = 0
    static func make(capacity: Int) -> Registry {
        struct Probe {
            var seed = 0
            func run() { print(seed) }
        }
        return Registry(capacity: capacity)
    }
}

protocol Sink {
    func accept(count: Int)
}
struct Tally {
    var count = 0
    let handler: (_ count: Int) -> Void
}
