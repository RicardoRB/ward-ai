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
