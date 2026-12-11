func run() {
    let token = NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { _ in }
    observer = NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
    NotificationCenter.default.addObserver(self, selector: #selector(done), name: name, object: nil)
    let text = "NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)"
    // NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil, using: handler)
}
