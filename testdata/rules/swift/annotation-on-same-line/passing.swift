struct Panel {
    @Published var title = ""
    @available(iOS 15, *) func refresh() {}
    let note = "@Published var other = 1"
}

// @Published
// var commented = 1
