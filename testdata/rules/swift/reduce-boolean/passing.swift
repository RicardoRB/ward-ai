let allNines = nums.allSatisfy { $0 == 9 }
let total = nums.reduce(0, +)
let ok = nums.reduce(into: true) { $0 = $0 && $1 == 9 }
// let allNines = nums.reduce(true) { $0 && $1 == 9 }
let ward1032_0 = "let allNines = nums.reduce(true) { $0 && $1 == 9 }"
let parity = bits.reduce(false) { $0 != $1 }
let even = bits.reduce(true) { a, b in a == b }
let odd = bits.reduce(false, { $0 != $1 })
