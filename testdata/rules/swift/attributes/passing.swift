struct Panel {
    @discardableResult
    func refresh() -> Int { 1 }
    @Published var title = ""
    @IBAction func tapped() {}
    let hint = "@discardableResult func again() {}"
}

// @discardableResult func commented() {}
