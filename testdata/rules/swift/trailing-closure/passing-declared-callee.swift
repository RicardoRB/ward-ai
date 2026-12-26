typealias Modifier = (inout String) -> Void
typealias Destination = (String) -> String
typealias Hook = Modifier
func download(_ url: String, requestModifier: Modifier? = nil, to destination: Destination? = nil) {}
func upload(modifier: Modifier? = nil, to destination: Destination? = nil) {}
func observe<Value>(initial: Value? = nil, onChange: @escaping () -> Void) {}
func prepare(hook: Hook? = nil, cleanup: (() -> Void)? = nil, then done: @escaping () -> Void) {}
struct Loader {
    init(name: String, prepare: Modifier? = nil, onReady: (() -> Void)? = nil) {}
}
func run() {
    // a trailing closure would bind to the defaulted parameter left out before the closure's own
    download("a", to: { $0 })
    upload(to: { $0 })
    _ = Loader(name: "b", onReady: { print("ready") })
    _ = Loader.init(name: "c", onReady: { print("ready") })
    prepare(then: { print("done") })
    // a left-out generic parameter may hold a closure too
    observe(onChange: { print("changed") })
}
