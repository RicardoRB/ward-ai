actor Store {
  var count = 0

  func bump(_ other: isolated Store) {
    other.count += 1
  }
}

func reset(_ store: isolated Store, to value: Int = 0) {
  store.count = value
}

func run(on actor: isolated (any Actor)? = #isolation) async {
  let isolated = 1
  print(isolated)
}

func compare(_ lhs: isolated Store, with rhs: Store) -> Bool {
  lhs.count == rhs.count
}
