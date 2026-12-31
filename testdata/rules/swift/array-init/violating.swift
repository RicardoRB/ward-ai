let a = values.map { $0 }
func copied(rows: [Int], count: Int?) {
    _ = rows.map { $0 }
}
func renamed(count: [Int]) {
    _ = count.map { $0 }
}
struct Source { func items() -> [Int] { [] } }
let drained = source.items().map { $0 }
