enum Choice {
    case nothing
    case some
}

func describe(_ choice: Choice?) -> Int {
    switch choice {
    case .none: return 0
    case .some: return 1
    }
}
// case none
let ward1032_0 = "case none"
enum Box {
    case none(Int)
    case _none
    case none_
}
struct Holder { let none = 1 }
