func run() {
    Task {
        do {
            try await load()
        } catch {
            print(error)
        }
    }
    let handle = Task { try await load() }
    Task { await refresh() }
    Task { _ = try? await load() }
    // Task { try await load() }
    let text = "Task { try await load() }"
}
func start(_ xs: [Int]?, ids: [Int]) {
    let mapped = ids.map { id in Task { try await load(id) } }
    let marked = ids.map({ id in Task(priority: .high) { try await load(id) } })
    let optional = xs?.map { Task { try await load($0) } }
    let chained = ids.filter { $0 > 0 }.map { id in
        // the value of the closure
        Task { try await load(id) }
    }
    let kept = ids.compactMap { id in Task(priority: .low) { try await load(id) } }
    let flat = ids.flatMap({ id in Task { try await load(id) } })
}

func make() -> Task<Int, Error> {
    Task { try await load() }
}

struct Loader {
    var task: Task<Int, Error> {
        Task { try await load() }
    }
}

func caught() {
    Task { return Result { try parse() } }
    Task { _ = Result(catching: { try parse() }) }
    Task { try! await load() }
    Task<Void, Never> { await refresh() }
    handle = Task { try await load() }
}

func returns() -> Task<Int, Error> {
    return Task { try await load() }
}

struct Returned {
    var pending: Task<Void, Error> { Task { try await work() } }
    var other: Task<Void, Error> {
        get { Task { try await work() } }
    }
}
