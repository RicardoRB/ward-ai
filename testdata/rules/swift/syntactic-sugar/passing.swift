let items: [Int] = []
// let items: Array<Int> = []
let ward1032_0 = "let items: Array<Int> = []"

func isEmpty(_ value: Any?) -> Bool {
    if case Optional<Any>.none = value { return true }
    return false
}
