struct Panel {
    @Published
    var title = ""

    @available(iOS 15, *)
    func refresh() {}
}
