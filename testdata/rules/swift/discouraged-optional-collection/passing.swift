let names: [String] = []
let ages: Int? = nil
// let names: [String]? = nil
let ward1032_0 = "let names: [String]? = nil"
final class Delegate: NSObject, UIApplicationDelegate {
  func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool { true }
}
extension Loader: Hashable {
  func load(items: Array<Int>?) {}
}
enum Mode: Int, Codable {
  case on
  func apply(names: [String]?) {}
}
final class Layout: BaseLayout {
  override func assignments() -> [Frame]? { nil }
  override func place(items: [Frame]?, around: [String: Int]?) {}
  override var tags: [String]? { nil }
  override var options: [String: Int]? {
    get { nil }
    set {}
  }
  override init(names: [String]?) {}
  override subscript(index: Int) -> [Frame]? { nil }
}
