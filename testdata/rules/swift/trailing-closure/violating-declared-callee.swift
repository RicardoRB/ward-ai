import Dispatch
struct Store {}
enum Method { case get, post }
typealias Headers = [String: String]
func perform(delay: Int, completion: () -> Void) {}
func fetch(_ path: String, into store: Store, then done: @escaping () -> Void, retries: Int = 0) {}
func listen(on queue: DispatchQueue = .main, onUpdate: @escaping (Int) -> Void) {}
protocol Retrier {}
func send(_ path: String, method: Method = .get, headers: Headers? = nil, retrier: (any Retrier)? = nil, then done: @escaping () -> Void) {}
struct Loader {
    init(name: String, onLoad: @escaping () -> Void) {}
}
func run(store: Store) {
    perform(delay: 1, completion: { print("done") })
    fetch("a", into: store, then: { print("x") })
    _ = Loader(name: "a", onLoad: { print("y") })
    listen(onUpdate: { print($0) })
    send("b", then: { print("sent") })
}
