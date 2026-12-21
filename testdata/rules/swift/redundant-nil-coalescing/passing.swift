let value = name ?? "none"
// let value = name ?? nil
let ward1032_0 = "let value = name ?? nil"
func doubles(settings: [String: Any?], once: Int??, name: String?) {
    let a = settings[key] ?? nil
    let b = once ?? nil
    let c = name ?? "none"
}
final class Store<Wrapped> {
    var values: [String: Int?] = [:]
    var twice: Int?? = nil
    func read(key: String) -> Int? {
        let first = values[key] ?? nil
        let second = self.values[key] ?? nil
        let third = twice ?? nil
        return first ?? second ?? third
    }
}
