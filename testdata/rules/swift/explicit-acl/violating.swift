enum Mode {}
final class Box {}
internal struct Pair {
  let left = 1
  static let shared = 2
  private(set) var count = 0
  init() {}
  override func reset() {}
  subscript(index: Int) -> Int { index }
  typealias Value = Int
}
static func helper() {}
internal let seed = 0
func next() {}
extension Pair {
  func total() {}
  static func make() {}
}
public extension Pair {
  let skipped = 1
  struct Inner {
    let inside = 2
  }
}
actor Worker {}
internal protocol Source {}
