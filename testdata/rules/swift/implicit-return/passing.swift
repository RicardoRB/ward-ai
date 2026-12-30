let a = values.map { $0 + 1 }
let b = values.map({ $0 + 1 })
let c = values.map { value in value + 1 }
let d = [1, 2].first(where: {
  true
})
func e() -> Int {
  0
}
class Box {
  func f() -> Int { 0 }
  var h: Bool { true }
  var i: Int {
    get {
      0
    }
  }
  var k: Int {
    set { stored = newValue }
    get { stored }
  }
  func load() -> Data? {
    do {
      return try loadData()
    } catch {
      return nil
    }
  }
  func twice() -> Int {
    let value = 4
    return value
  }
  func early() -> Int {
    return 3
    let unused = 2
  }
  init(count: Int) {
    if count < 3 {
      self.count = 1
      return
    }
    self.count = 2
  }
  init?() {
    let value = 1
    return nil
  }
  subscript(index: Int) -> Int {
    let result = index
    return result
  }
}
protocol Shape {
  var area: Double { get }
  func scale() -> Double
}
struct Failable {
    init?(string: String) { return nil }
}
struct Initializers {
    init() {
        return
    }
}
func leave() { return }
let stop = { return }
var nothing: Void { return }
