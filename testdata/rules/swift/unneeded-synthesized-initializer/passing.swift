struct S {
  let a: Int
  var b: String
  init(a: Int, c: String) {
    self.a = a
    self.b = c
  }
}
struct T {
  let a: Int = 0
  init(a: Int) {
    self.a = a
  }
}
struct U {
  let a: Int
  init?(a: Int) {
    self.a = a
  }
}
struct V {
  let a: Int
  init(_ a: Int) {
    self.a = a
  }
}
struct W {
  let a: Int
  init(a: Int = 0) {
    self.a = a
  }
}
struct X {
  let a: Int
  private var b = 0
  init(a: Int) {
    self.a = a
  }
}
struct Y {
  let a: Int
  public init(a: Int) {
    self.a = a
  }
}
struct Z {
  let a: Int
  private init(a: Int) {
    self.a = a
  }
}
