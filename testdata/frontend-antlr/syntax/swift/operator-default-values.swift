func combine(_ c: @escaping ((Int, Int) -> Int) = (+)) -> Int {
    c(1, 2)
}

func reduce(using step: (Int, Int) -> Int = (*), from start: Int = 1) -> Int {
    step(start, 2)
}

let joined = [1, 2].reduce(0, +)
let picked = combine((-))
