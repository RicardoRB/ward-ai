func connect(port: Int, host: String = "x") {}
func build(a: Int, b: Int = 1, c: Int = 2) {}
func load(retries: Int = 1, completion: () -> Void) {}
func plain(a: Int, b: Int) {}
// func connect(host: String = "x", port: Int) {}
let text = "func connect(host: String = \"x\", port: Int) {}"
typealias Handler = () -> Void
func stream(on queue: Int = 1, handler: @escaping Handler) {}
func watch(onQueue queue: Int = 1, listener: @escaping @Sendable (Int) -> Void) {}
class Child: Base {
    override func draw(bar: Int = 0, baz: String) {}
    override init?(for date: Date = Date(), coordinate: Coordinate) {}
}
func trail(a: Int, b: Int = 0, then: () -> Void) {}
