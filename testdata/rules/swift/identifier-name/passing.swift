let width = 1
struct Sales {
    static func < (lhs: Sales, rhs: Sales) -> Bool { true }
    func total<Amount>(of amount: Amount) -> Amount { amount }
}
enum User {
    case `default`
}
func label(_ language: Language, _ money: Money) -> String {
    switch language {
    case .fr: return "French"
    case .NZD: return "dollar"
    default: return ""
    }
}
func unwrap(_ value: Item?) -> Int {
    switch value {
    case .some(let item): return item.count
    case .none: return 0
    }
}
func handle(_ value: Int?, items: [Int]) {
    if let count = value { _ = count }
    _ = items.map { item in item }
    for (index, element) in items.enumerated() { _ = index + element }
}
struct Fine {
    init(data: Int) {}
    static let appGoToLogin = "a"
}
class Sub: Base {
    override var i: Int { 0 }
    override func IsOperator() {}
    override public func go() {}
}
let id = 1
let URL = 2
