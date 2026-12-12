let bar = values.reduce(into: "") { $0 += "\($1)" }
let sum = values.reduce(0, +)
// let bar = values.reduce("abc") { $0 + "\($1)" }
let ward1032_0 = "let bar = values.reduce(\"abc\") { $0 + \"\\($1)\" }"
