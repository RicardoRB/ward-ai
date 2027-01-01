struct Counter {
    @State private var count = 0
}

struct Model {
    @StateObject private var store = Store()
    @State fileprivate var open = false
}
// @State var count = 0
let ward1032_0 = "@State var count = 0"
struct Meter: View {
    var reading: Int {
        @State
        var local: Int = 3
        return local
    }

    var body: some View {
        content { @State var inner = 0 }
    }
}
#Preview {
    @Previewable @State var on = true
}
