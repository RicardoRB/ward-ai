func run() {
    print(1)
}
func check(flag: Bool) {
    if flag {
        print(2)
    }
    let callback = { print(1) }
    let text = "func run() {}"
    // func run() {}
}
protocol Task {
    func run()
}
func ignoring(stream: Stream) {
    let a = stream.map { _ in }
    let b = { _, _ in }
    let c = { (_: Int) in }
    let d = { (_: Int, _: String) in }
    stream.forEach { _ in }
}
final class Owner {
    isolated deinit {
        print(1)
    }
}
final class Released {
    nonisolated deinit {}
}
final class Spread {
    nonisolated deinit {
    }
}
final class Decorated {
    @objc
    nonisolated deinit
    {
    }
}
final class Hopping {
    isolated deinit {}
}
final class Pinned {
    @MainActor deinit {}
}
final class Qualified {
    @_Concurrency.MainActor
    deinit {}
}
final class Custom {
    @objc @StorageActor deinit {}
}
