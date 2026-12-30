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
// nothing in the file says what these are
let value = lookup ?? nil
func unknown(box: Box?, any: Any) {
    let d = remote[key] ?? nil
    let e = fetch() ?? nil
    let f = box?.title ?? nil
    let g = any as? Int? ?? nil
    let h = (try? decode()) ?? nil
}
// a member of a sequence of optionals is a double optional, which `?? nil` flattens
func firsts(errors: [Error?], other: [(any Error)?], numbers: Array<Int?>, lookup: Dictionary<String, Int?>, box: Box?) {
    var queue: [Int?] = numbers
    let a = errors.first ?? nil
    let b = other.last ?? nil
    let c = numbers.min() ?? nil
    let d = numbers.max() ?? nil
    let e = errors.randomElement() ?? nil
    let f = queue.popLast() ?? nil
    let g = errors.first(where: { $0 == nil }) ?? nil
    let h = lookup.values.first ?? nil
    let i = box?.items.first ?? nil
    let j = lookup["a"] ?? nil
    let first = errors.first
    let k = first ?? nil
}
// the alias makes one written mark two optionals
typealias Maybe = Int?
typealias Again = Maybe
func aliased(one: Maybe?, two: Again?, table: [String: Maybe], list: [Maybe], unwrapped: Int!?) {
    let a = one ?? nil
    let b = two ?? nil
    let c = table["a"] ?? nil
    let d = list[0] ?? nil
    let e = unwrapped ?? nil
}
extension Sequence {
    func pick(head: Element?) { _ = head ?? nil }
}
// the same name bound without a written type may be anything
func text(label: String?) {}
func rebound(rows: [Int??], source: Source) {
    for label in rows { _ = label ?? nil }
    rows.forEach { label in _ = label ?? nil }
    if let label = source.label { _ = label ?? nil }
    guard case .some(let label) = source.state else { return }
    if case let label? = source.state { _ = label ?? nil }
    go { [label = source.label] in _ = label ?? nil }
    _ = label ?? nil
}
// declared somewhere else than the read can see
func elsewhere() { _ = hidden ?? nil }
func holder(hidden: Int?) {}
struct Variadic {
    func all(parts: String?...) { _ = parts ?? nil }
}
// a call whose result the file does not settle
func twin() -> Int? { nil }
func twin(of: Int) -> Int?? { nil }
struct Other {
    func twin() -> Int?? { nil }
}
func generic<T>() -> T? { nil }
func shadowed() -> Int? { nil }
func calls(shadowed: () -> Int??) {
    _ = twin() ?? nil
    _ = generic() ?? nil
    _ = shadowed() ?? nil
    _ = client.load() ?? nil
}
func inherited() -> Int? { nil }
final class Child: Parent {
    func read() { _ = inherited() ?? nil }
}
// `first` of the project's own type may return anything
func own(playlist: Playlist, seen: Set<Int>, nested: Array<Optional<Int>>, deep: Optional<Int>?, spelled: Optional<Int>) {
    _ = playlist.first ?? nil
    _ = playlist.randomElement() ?? nil
    _ = seen.popLast() ?? nil
    _ = seen.last ?? nil
    _ = nested.first ?? nil
    _ = deep ?? nil
}
func wrapped(spelled: Optional<Int>?) { _ = spelled ?? nil }
// the file gives sequences a `min` of its own
extension Sequence {
    func min() -> Int?? { nil }
}
func overridden(scores: [Int]) { _ = scores.min() ?? nil }
// the nearest declaration decides
struct Shadowed {
    var mark: Int?
    func read(mark: Int??) { _ = mark ?? nil }
}
func unwritten(count: Int?, source: Source) {
    if source.ready { let count = source.count; _ = count ?? nil }
}
func closureShadow(total: Int?, source: Source) {
    source.each { total in _ = total ?? nil }
}
func branches() {
    #if DEBUG
    let flagged: Int? = nil
    #else
    let flagged: Int?? = nil
    #endif
    _ = flagged ?? nil
}
func produce() -> Int? { nil }
func replaced(source: Source) {
    let produce = { source.value }
    _ = produce() ?? nil
}
// `catch` binds `error` by itself
final class Failing {
    var error: Int?
    func run() {
        do { try work() } catch { _ = error ?? nil }
    }
}
// a member of the superclass would win over the value of the file
let shared: Int? = nil
final class Derived: Base {
    func read() { _ = shared ?? nil }
}
// the names these statements bind have no written type
func bodies(amount: Int?, source: Source) {
    if let amount = source.amount { _ = amount ?? nil }
    for amount in source.amounts { _ = amount ?? nil }
}
// `peek` may run after the local is declared
let early: Int? = nil
func ordering() {
    func peek() { _ = early ?? nil }
    let early: Int?? = nil
}
