func helper() -> Int {
    return 1
}
func used() -> Int {
    return 2
}
let value = used()
@resultBuilder
struct LineBuilder {
    static func buildBlock(_ parts: Int...) -> Int { parts.count }
    static func buildNothing() -> Int { 0 }
}
struct Plain {
    func dynamicallyCall(withArguments values: [Int]) -> Int { values.count }
    static func buildEither(first: Int) -> Int { first }
}

struct Weight {
    static func -- (left: Weight, right: Weight) -> Weight { left }
}

@resultBuilder
struct OuterBuilder {
    static func buildBlock(_ parts: Int...) -> Int { parts.count }
    struct Inner {
        static func buildBlock(_ parts: Int...) -> Int { parts.count }
    }
}

infix operator <+>
func <+> (left: Int, right: Int) -> Int { left }
let text = "a <+> b"
print(text)
