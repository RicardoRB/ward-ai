struct Panel {
    @discardableResult
    func refresh() -> Int { 1 }
    @Published var title = ""
    @IBAction func tapped() {}
    let hint = "@discardableResult func again() {}"
}

// @discardableResult func commented() {}
@objc
@IBAction func pressed() {}
@objc(press:)
@IBAction func held() {}
@objc
@NSManaged func stored()
@testable import Shop
@available(iOS 13, *)
struct Shelf {}
func keep(_ body: @escaping @autoclosure () -> Int) {}
@objc var tag = 1
@IBAction func tapped() {}
@NSManaged var name: String

struct Qualified {
    @SwiftUI.State var count = 0
}
