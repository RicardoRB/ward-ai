struct Counter {
    @State private var count = 0
}

struct Model {
    @StateObject private var store = Store()
    @State fileprivate var open = false
}
// @State var count = 0
let ward1032_0 = "@State var count = 0"
