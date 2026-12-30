typealias Name = String
func known(name: String?, tags: [String: Int], items: [Int?]) {
    let a = name ?? nil
    let b = tags[key] ?? nil
    let c = items[0] ?? nil
    let d = (name) ?? nil
    let e = other ?? name ?? nil
}
final class Catalog {
    var title: (any CustomStringConvertible)?
    var names: [String] = []
    var index: [String: Name] = [:]
    var best: Name?
    func pick(other: Int) {
        let a = self.title ?? nil
        let b = index["first"] ?? nil
        let c = best ?? nil
        label = best ?? nil
        let d = find(other) ?? nil
        let e = self.find(other) ?? nil
    }
    func find(_ key: Int) -> String? { names.first }
}
func load() -> Data? { nil }
func run() {
    let data = load() ?? nil
}
// an element of a sequence of plain values is a single optional
final class Queue {
    var pending: [Job] = []
    func drain(names: [String], seen: Set<Int>, rows: Array<Row>, table: Dictionary<String, Int>, flag: Optional<Bool>) {
        let a = names.first ?? nil
        let b = names.last ?? nil
        let c = names.min() ?? nil
        let d = names.max() ?? nil
        let e = names.randomElement() ?? nil
        let f = pending.popLast() ?? nil
        let g = names.first(where: { $0.isEmpty }) ?? nil
        let h = names.last { $0.isEmpty } ?? nil
        let i = self.pending.first ?? nil
        let j = seen.first ?? nil
        let k = rows.first ?? nil
        let l = table["a"] ?? nil
        let m = flag ?? nil
    }
}
// the nearest declaration is the one read, whatever others of the name say
func single(_ value: Int?) -> Int? { return value ?? nil }
func double(_ value: Int??) -> Int? { return value ?? nil }
func doubleFirst(_ number: Int??) -> Int? { return number ?? nil }
func singleAfter(_ number: Int?) -> Int? { return number ?? nil }
func typed(_ item: Int?) { _ = item ?? nil }
func untyped(_ item: Outer) { _ = item ?? nil }
func untypedFirst(_ entry: Outer) { _ = entry ?? nil }
func typedAfter(_ entry: Int?) { _ = entry ?? nil }
struct Hiding {
    var held: Int??
    func read(held: Int?) { _ = held ?? nil }
}
struct Owner {
    var own: Int?
    func read(own: Int??) { _ = self.own ?? nil }
}
struct Account { var balance: Int? }
struct Ledger { var balance: Int?? }
extension Account {
    func shown() -> Int? { balance ?? nil }
}
struct North { struct Code { var digit: Int?; func read() { _ = digit ?? nil } } }
struct South { struct Code { var digit: Int?? } }
func relabel(label: Int?) { let label = label ?? nil }
func after(caption: Int?, source: Source) {
    if let caption = source.caption { _ = caption }
    _ = caption ?? nil
}
struct Report {
    var error: Error?
    func show(error: Error?) {
        _ = self.error ?? nil
        _ = error ?? nil
    }
}
func twin() -> Int? { nil }
struct Elsewhere { func twin() -> Int?? { nil } }
func taking(twin: Int??) {}
func calls() {
    _ = twin() ?? nil
}
