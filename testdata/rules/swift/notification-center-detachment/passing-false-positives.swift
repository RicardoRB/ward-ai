final class Cell: NSObject {
    var player: AVPlayer?
    func stop() {
        player?.removeObserver(self, forKeyPath: "rate", context: nil)
    }
}
