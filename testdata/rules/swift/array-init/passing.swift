let a = Array(values)
let b = values.map { $0 * 2 }
// let a = values.map { $0 }
let ward1032_0 = "let a = values.map { $0 }"
func mapped(count: Int?, outcome: Result<Int, Failure>, table: [String: Int], rows: [Int]) {
    _ = count.map { $0 }
    _ = outcome.map { $0 }
    _ = table["a"].map { $0 }
    _ = rows.first.map { $0 }
}
func measure() -> Int? { nil }
let measured = measure().map { $0 }
