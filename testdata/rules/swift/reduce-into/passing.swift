let bar = values.reduce(into: "") { $0 += "\($1)" }
let sum = values.reduce(0, +)
// let bar = values.reduce("abc") { $0 + "\($1)" }
let ward1032_0 = "let bar = values.reduce(\"abc\") { $0 + \"\\($1)\" }"
let joined = values
    .map { $0 + 1 }
    .reduce(into: []) { $0.append($1) }
let outer = counts
    .reduce(0, +)
    .description
    .reduce(into: "") { $0 += String($1) }
