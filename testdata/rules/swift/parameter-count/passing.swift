struct Client {
    init(host: String, port: Int = 80, secure: Bool = false) {
        self.host = host
    }

    func process(first: Int, second: Int, third: Int, fourth: Int, fifth: Int) -> Int {
        return first
    }
}

final class Screen: Base {
    override func draw(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {}
    override init(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) {
        super.init()
    }
    public required init?(a: Int, b: Int, c: Int, d: Int, e: Int, g: Int) {
        nil
    }
}
