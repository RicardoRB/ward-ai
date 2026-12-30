class Watcher {
    func stop() {
        center.removeObserver(self)
    }
}
final class Watching {
    let center: NotificationCenter
    var bus = NotificationCenter.default
    let relay: AppNotificationCenter
    func stop() {
        NotificationCenter.default.removeObserver(self)
        center.removeObserver(self)
        bus.removeObserver(self)
        relay.removeObserver(self)
        NSWorkspace.shared.notificationCenter.removeObserver(self)
        unknown.removeObserver(self)
    }
}
