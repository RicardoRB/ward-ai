func run() {
    NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { _ in }
    NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
}

func silent(center: NotificationCenter) {
    center.addObserver(forName: name, object: nil, queue: nil, using: handler)
}

func nothing(center: NotificationCenter) -> Void {
    center.addObserver(forName: name, object: nil, queue: nil, using: handler)
}

func two(center: NotificationCenter) -> Int {
    center.addObserver(forName: name, object: nil, queue: nil, using: handler)
    return 1
}

func each(center: NotificationCenter, names: [Name]) {
    names.forEach { center.addObserver(forName: $0, object: nil, queue: nil, using: handler) }
}

struct Watcher {
    var watched: Void { center.addObserver(forName: name, object: nil, queue: nil) { _ in } }
}
