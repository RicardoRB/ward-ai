let a = myList.sorted().first
let b = myList.sorted(by: { $0 < $1 }).last
let c = names.filter { $0.count > 1 }.sorted().first
let d = names.sorted().first?.count
run(names.sorted().last)
