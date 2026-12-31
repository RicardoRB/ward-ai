func total(_ values: [Int]) -> Int {
    return values.reduce(0, +)
}

func log(_ text: String) {
    guard !text.isEmpty else { return }
    print(text)
}

func make() {
    let transform = { (value: Int) -> Int in
        return value + 1
    }
    _ = transform(1)
}

// return print(text) in a comment
let note = "return print(text)"
func outer() {
    var size: Int { return 1 }
    var long: Int {
        get { return 1 }
    }
    let make = { return 1 }
    return;
}
func typed() -> Int { return 1 }
struct Token { init?() { return nil } }
