let allNines = nums.reduce(true) { $0 && $1 == 9 }
let anyNines = nums.reduce(false, { $0 || $1 == 9 })
let mixed = nums.reduce(false) { $0 || $1 != 9 }
let called = nums.reduce(true) { $0 && check($1 != 0) }
