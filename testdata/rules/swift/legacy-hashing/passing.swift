struct Key {
    func hash(into hasher: inout Hasher) {}
}
// var hashValue: Int { 0 }
let ward1032_0 = "var hashValue: Int { 0 }"
var hashValue: Int { 3 }
struct Label {
    var hashValue: String { "x" }
}
struct Shared {
    static var hashValue: Int { 1 }
    class var other: Int { 2 }
}
func local() {
    let hashValue = 4
    _ = hashValue
}
