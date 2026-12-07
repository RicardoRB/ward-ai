let a = values.map { value in
  return value + 1
}
let b = values.map {
  return $0 + 1
}
let c = values.map({ return $0 + 1 })
let d = [1, 2].first(where: {
  return true
})
func e() -> Int {
  return 0
}
class Box {
  func f() -> Int { return 0 }
  func g() {
    return
  }
  var h: Bool { return true }
  var i: Int {
    get {
      return 0
    }
  }
  static var j: Int {
    return 0
  }
  init() {
    return
  }
  init?(flag: Bool) {
    return nil
  }
  subscript(index: Int) -> Int {
    return index
  }
}
