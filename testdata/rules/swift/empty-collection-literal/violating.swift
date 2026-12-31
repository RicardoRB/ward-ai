let a = myArray == []
let b = myDict != [:]
let c = myArray == [ ]
struct Flags: OptionSet, ExpressibleByArrayLiteral {}
struct Bag: ExpressibleByArrayLiteral, Equatable {
    var isEmpty: Bool { true }
}
func check(flags: Flags, bag: Bag, payload: [Int]) {
    _ = flags == []
    _ = bag == []
    _ = payload != []
}
