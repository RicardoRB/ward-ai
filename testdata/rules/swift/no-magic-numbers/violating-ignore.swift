func f(_ b: Double) -> Double {
  let a = b + 2.0
  let c = b + 3
  return a * c
}

final class SpecTests: SpecBase {
  func g() -> Int { return Int(4) }
}

final class Other: Base {
  func h() -> Int { return Int(5) }
}
