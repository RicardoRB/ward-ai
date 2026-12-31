class Watcher {
    func start() { observe(\.name) }
}
// func start() { self.addObserver(self, forKeyPath: "name", options: [], context: nil) }
let ward1032_0 = "func start() { self.addObserver(self, forKeyPath: \"name\", options: [], context: nil) }"
func watch(keys: [String], key: String) {
    defaults.addObserver(self, forKeyPath: key, options: [], context: nil)
    for name in keys {
        defaults.addObserver(self, forKeyPath: name, options: [], context: nil)
    }
}
NotificationCenter.default.addObserver(self, selector: #selector(changed), name: note, object: nil)

final class Shadowed: NSObject {
    func nested(key: String) {
        func inner() {
            let key = "name"
        }
        model.addObserver(self, forKeyPath: key, options: [], context: nil)
    }

    func ended(key: String) {
        run {
            let key = "name"
        }
        model.addObserver(self, forKeyPath: key, options: [], context: nil)
    }
}
