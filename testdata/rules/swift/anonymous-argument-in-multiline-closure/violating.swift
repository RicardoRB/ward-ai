let doubled = values.map {
  let base = $0
  return base * 2
}

let pairs = values.reduce(0) {
  $0 + $1
}

let outer = values.map {
  items.filter { $0 > 1 }
  return $0
}
