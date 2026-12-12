struct Panel {
    @discardableResult func refresh() -> Int { 1 }
    @Published
    var title = ""
}
