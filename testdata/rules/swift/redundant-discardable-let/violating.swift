func compute() -> Int { 1 }
func run() {
    let _ = compute()
}
struct Panel {
    @MainActor func refresh() {
        let _ = compute()
    }
    func body(text: String) -> some View {
        let _ = compute()
        return Text(text)
    }
    func scene(content: Content) -> some View {
        let _ = compute()
        return content
    }
}
