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
