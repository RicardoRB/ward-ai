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
