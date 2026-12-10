func describe(_ value: Int, _ pair: (Int, Int)) -> String {
  switch value {
  case 1: return "one"
  case let other: return "other \(other)"
  default: return "many"
  }
}

func named(_ value: String?) -> Int {
  switch value {
  case "a": return 1
  case .some(let text) where text.isEmpty: return 2
  case .some(let text)
    where text.count > 3: return 3
  case .none,
    .some: return 4 // trailing comment
  }
}
