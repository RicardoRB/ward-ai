let names: [String]? = nil
let ages: [String: Int]? = nil
final class Plain {
  func run(names: [String]?) {}
  var tags: Set<String>?
}
final class Delegate: NSObject {
  var options: [String: Int]?
  func run() -> [Int]? { nil }
}
func free(items: Array<Int>?) {}
struct Loader: Fetching {
  init(tags: Set<String>?) {}
}
