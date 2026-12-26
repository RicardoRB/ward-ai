func used() -> Int {
    return 2
}
let value = used()
public func exported() {}
@objc func selectorTarget() {}
protocol Drawable {
    func draw()
}
struct Canvas: Drawable {
    func draw() {}
}
enum Config {
    static func baseURL() -> String { "https://example.test" }
    static func timeout() -> Int { 3 }
    static func retries() -> Int { 2 }
    static func label(for name: String) -> String { name }
    static func detail() -> String { "detail" }
}
let summary = "url \(Config.baseURL()) timeout \(Config.timeout())"
let multiline = """
    retries: \(Config.retries())
    label: \(Config.label(for: "a"))
    nested: \("x \(Config.detail())")
    """
