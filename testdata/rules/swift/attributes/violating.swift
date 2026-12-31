struct Panel {
    @discardableResult func refresh() -> Int { 1 }
    @Published
    var title = ""
}
@objc func shown() {}
@discardableResult @IBAction func counted() -> Int { 1 }
@available(iOS 13, *)
@MainActor @IBAction func drawn() {}
