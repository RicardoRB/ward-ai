func run() {
    let token = NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { _ in }
    observer = NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
    NotificationCenter.default.addObserver(self, selector: #selector(done), name: name, object: nil)
    let text = "NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)"
    // NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
}

func observe(center: NotificationCenter, name: Name) -> Any {
    center.addObserver(forName: name, object: nil, queue: nil, using: handler)
}

func observeAll(center: NotificationCenter, names: [Name]) -> [Any] {
    names.map { center.addObserver(forName: $0, object: nil, queue: nil, using: handler) }
}

struct Watcher {
    var token: Any {
        center.addObserver(forName: name, object: nil, queue: nil) { _ in }
    }
}

func choose(on: Bool) {
    let token = if on {
        center.addObserver(forName: name, object: nil, queue: nil, using: handler)
    } else {
        other
    }
    keep(token)
}

func store(center: NotificationCenter, name: Name) -> Any {
    tokens.append(center.addObserver(forName: name, object: nil, queue: nil, using: handler))
    observers["a"] = center.addObserver(forName: name, object: nil, queue: nil, using: handler)
    keep([center.addObserver(forName: name, object: nil, queue: nil, using: handler)])
    run { return center.addObserver(forName: name, object: nil, queue: nil, using: handler) }
    return center.addObserver(forName: name, object: nil, queue: nil, using: handler)
}
