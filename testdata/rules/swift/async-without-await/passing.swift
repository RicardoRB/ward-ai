func load() async -> Int {
    return await fetch()
}
protocol Loader {
    func load() async -> Int
    func save(_ value: Int, to target: String) async throws
}
protocol Cached: Loader {}
struct Fixed: Cached {
    func load() async -> Int { 42 }
}
final class Store {}
extension Store: Loader {
    func load() async -> Int { 1 }
    func save(_ value: Int, to target: String) async throws {}
}
final class Session: NSObject, URLSessionDataDelegate {
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse) async -> URLSession.ResponseDisposition {
        .allow
    }
}
struct OpenThing {}
extension OpenThing: AppIntent {
    func perform() async throws -> some IntentResult { .result() }
}

@concurrent func background() async -> Int {
    42
}
struct Generate: CommandPlugin {
    func performCommand(context: PluginContext, arguments: [String]) async throws {}
}
struct Build: BuildToolPlugin {
    func createBuildCommands(context: PluginContext, target: Target) async throws -> [Command] { [] }
}
func byName() async {}
func labelled(value: Int) async {}
func start() {
    run(byName)
    let handler = labelled(value:)
}
struct Jobs {
    func bare() async {}
    func own() async {}
    static func shared() async {}
    func member() async {}
    func returned() async {}
    func listed() async {}
    func schedule() {
        run(bare)
        run(self.own)
        run(Jobs.shared)
    }
    func make() -> () async -> Void {
        returned
    }
}
extension Jobs {
    func all() {
        let both = [listed]
    }
}
func hand(jobs: Jobs) {
    run(jobs.member)
}
class Parent {
    func inherited() async {}
}
final class Child: Parent {
    func start() {
        run(inherited)
    }
}
struct Options {
    @Sendable static func complete() async -> [String] { [] }
    static func suggest() async -> [String] { [] }
    @Option(completion: .custom(complete))
    var first: String
    @Option(completion: .custom(Options.suggest))
    var second: String
}
func pull() async {
    async let value = make()
}
func branch(flag: Bool) async {
    do {
        async let value = make()
    }
}
actor Store {
    init() async { await load() }
}
func outer() async {
    func inner() async { await step() }
    await inner()
}
func drain(items: AsyncStream<Int>) async {
    for await item in items { print(item) }
}
func poll() async {
    while let item = await next() { print(item) }
}
class Child: Base {
    override func refresh() async {}
}
