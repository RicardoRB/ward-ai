func compute() -> Int { 1 }
func run() {
    _ = compute()
}
// let _ = compute()
let ward1032_0 = "let _ = compute()"
func content() {
    Wrapper { state in
        let _ = log.append(state)
        Text("shown")
    }
}
struct Content: View {
    var body: some View {
        let _ = tick
        Text("shown")
    }
}
struct Panel {
    @ViewBuilder
    func badge() -> some View {
        let _ = tick
        Text("shown")
    }
    @MainActor @SceneBuilder func scenes() -> some Scene {
        let _ = tick
        Window()
    }
    @Kit.PageBuilder
    func page() -> Page {
        let _ = tick
        Heading()
    }
    func body(content: Content) -> some View {
        let _ = tick
        content
    }
    func makeBody(configuration: Configuration) -> some View {
        let _ = tick
        configuration.label
    }
    @ViewBuilder
    subscript(row: Int) -> some View {
        let _ = tick
        Text("row")
    }
}
func others() {
    if let _ = compute() {}
    guard let _ = compute() else { return }
    while let _ = compute() {}
    let _: Int = compute()
}
func later() async {
    async let _ = compute()
}

@resultBuilder
struct RowMaker {
    static func buildBlock(_ rows: Int...) -> Int { rows.count }
}

@RowMaker func builtRows() -> Int {
    let _ = warmUp()
    1
}

@SwiftUI.ViewBuilder func qualifiedRows() -> some View {
    let _ = warmUp()
    Text("row")
}

struct Framed: ViewModifier {
    func body(content: Content) -> some View {
        let _ = warmUp()
        content
    }
}
