func run() {
    Task {
        try await load()
    }
    Task(priority: .background) { try await save() }
}
func start(_ ids: [Int]) {
    ids.forEach { id in Task { try await load(id) } }
    ids.map { id in
        log(id)
        Task { try await load(id) }
    }
    ids.transform { id in Task { try await load(id) } }
    ids.map { id in
        if id > 0 {
            Task { try await load(id) }
        }
    }
    ids.map { id in
        run {
            Task { try await load(id) }
        }
    }
    ids.map({ id in
        log(id)
        Task(priority: .high) { try await load(id) }
    })
}

func dropped() {
    Task { try await load() }
}

func both() {
    Task {
        let parsed = Result { 1 }
        try await load(parsed)
    }
}

struct Queue {
    var pending: Void { Task { try await work() } }
    var empty: () {
        get { Task { try await work() } }
    }
}
