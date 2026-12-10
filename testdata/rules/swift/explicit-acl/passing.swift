internal enum Mode {
  case first
  case second
}
public final class Box {
  private let secret = 1
  public private(set) var count = 0
  internal init() {}
  deinit {}
  internal func run() {
    let local = 1
    func inner() {}
    let closure = { let value = 2 }
  }
}
internal
class Spaced {
  private let bar = 5
}
internal protocol Source {
  func produce()
  var value: Int { get }
}
extension Box: Equatable {}
extension Box {
  internal func total() {}
}
private extension Box {
  var hidden: Bool { true }
  struct Nested {
    let member = 2
  }
}
private struct Hidden {
  let member = 1
  enum Kind {}
}
fileprivate class Local {
  var member = 1
}
