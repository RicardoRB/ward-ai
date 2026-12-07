let doubled = [1, 2].map { value in
    value * 2
}

let g = { a in a }
let h = { [weak self] (a: Int) in
  a
}
