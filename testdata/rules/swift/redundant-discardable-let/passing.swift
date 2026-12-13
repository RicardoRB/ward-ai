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
