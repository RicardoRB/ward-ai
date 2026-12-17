func run() {
    NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { _ in }
    NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
}
