func run() {
    Task {
        try await load()
    }
    Task(priority: .background) { try await save() }
}
