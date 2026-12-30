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
