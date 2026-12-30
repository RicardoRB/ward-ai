let a = myArray.isEmpty
let b = myArray == [1]
// let a = myArray == []
let ward1032_0 = "let a = myArray == []"
enum Payload: ExpressibleByArrayLiteral, Equatable {
    case none
}
func compare(payload: Payload, list: [Int]) {
    _ = payload == []
    var items = list
    items = []
    _ = items.isEmpty
}
