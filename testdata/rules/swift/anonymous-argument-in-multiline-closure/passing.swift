let single = values.map { $0 * 2 }

let named = values.map { value in
  let base = value
  return base * 2
}

let nested = values.map { item in
  items.filter { $0 > item }
}

let price = "$0"
