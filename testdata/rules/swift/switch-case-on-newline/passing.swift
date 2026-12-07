func describe(_ value: Int) -> String {
  switch value {
  case 1:
    return "one"
  case let other where other > 10:
    return "big"
  case 2: // two
    return "two"
  case 3,
    4:
    return "few"
  default:
    return "many"
  }
}

enum Environment {
  case development(url: String)
  case staging
}

func other(_ values: [String: Int]) -> Int {
  if case .some(let x) = values["a"] { return x }
  let keyed = [caseKey: 1]
  do {
    return try load()
  } catch { throw error }
}
