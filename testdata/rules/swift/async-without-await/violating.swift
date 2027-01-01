func load() async -> Int {
    return 1
}
protocol Loader {
    func load() async -> Int
}
struct Other: Loader {
    func load() async -> Int { 1 }
    func load(again: Bool) async -> Int { 2 }
    func nested() async -> Int {
        func inner() async -> Int { 3 }
        return 4
    }
}
struct Plain {
    func load() async -> Int { 5 }
}
final class Fetcher: NSObject, URLSessionDataDelegate {
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse) async -> URLSession.ResponseDisposition {
        .allow
    }
    func perform() async throws {}
}
struct NotAnIntent {
    func perform() async throws {}
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse) async -> Int { 1 }
}
struct NotAPlugin {
    func performCommand(context: PluginContext, arguments: [String]) async throws {}
}
func called() async {}
func shadowed() async {}
func labelledOnly(value: Int) async {}
func start(shadowed: Int) async {
    await called()
    run(shadowed)
    run(labelledOnly(value: 1), value: \.called)
}
struct First {
    func twin() async {}
    func kept() async {}
}
struct Second {
    var kept = 0
    func twin() async {}
    func go(other: Second) {
        run(First.twin)
        log(other.kept)
    }
}
func wrapped() async {
    let task = {
        async let value = make()
    }
}
