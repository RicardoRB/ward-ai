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
@resultBuilder
struct LineBuilder {
    static func buildBlock(_ parts: Int...) -> Int { parts.count }
    static func buildExpression(_ part: Int) -> Int { part }
    static func buildOptional(_ part: Int?) -> Int { part ?? 0 }
    static func buildEither(first: Int) -> Int { first }
    static func buildArray(_ parts: [Int]) -> Int { parts.count }
    static func buildFinalResult(_ part: Int) -> Int { part }
    static func buildLimitedAvailability(_ part: Int) -> Int { part }
    static func buildPartialBlock(first: Int) -> Int { first }
}
@dynamicCallable
struct Caller {
    func dynamicallyCall(withArguments values: [Int]) -> Int { values.count }
}
let answer = Caller()(1)
struct Payload: Codable {
    var version = 1
}
final class BadgeTests: XCTestCase {
    func testBadge() {}
}
if let shown = used() as Int? { _ = shown }
struct Screen_Previews: PreviewProvider {
    static var previews: Int { used() }
}
struct Panel {
    @IBAction func pressed() {}
}
class Child: Parent {
    override func refresh() {}
}
@main
struct Starter {
    static func main() {}
}

struct Scale {
    func callAsFunction(_ value: Int) -> Int { value }
    static func == (left: Scale, right: Scale) -> Bool { true }
    static func + (left: Scale, right: Scale) -> Scale { left }
}

func scaled(one: Scale, two: Scale) -> Scale {
    let same = one != two
    return same ? one + two : one
}

let outcome = scaled(one: Scale(), two: Scale())(1)

@Swift.resultBuilder
struct QualifiedBuilder {
    static func buildBlock(_ parts: Int...) -> Int { parts.count }
}

infix operator <~>
func <~> (left: Int, right: Int) -> Int { left }
let shown = "\(1 <~> 2)"
print(shown)
