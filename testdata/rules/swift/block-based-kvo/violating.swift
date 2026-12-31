class Watcher {
    func start() { self.addObserver(self, forKeyPath: "name", options: [], context: nil) }
    override func observeValue(forKeyPath keyPath: String?) {}
}
let statusPath = "status"
func observe() {
    player.addObserver(self, forKeyPath: #keyPath(Player.rate), options: [], context: nil)
    player.addObserver(self, forKeyPath: statusPath, options: [], context: nil)
    player.addObserver(self, forKeyPath: Player.statusName, options: [], context: nil)
}

func rebind(names: [String]) {
    for field in names {}
    defaults.addObserver(self, forKeyPath: field, options: [], context: nil)
}

func shadowedKey(key: String, target: NSObject) {
    do {
        let key = "name"
        target.addObserver(self, forKeyPath: key, options: [], context: nil)
    }
}

final class Literal: NSObject {
    func shadowing(key: String) {
        let key = "name"
        model.addObserver(self, forKeyPath: key, options: [], context: nil)
    }
}
