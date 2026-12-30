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

final class Holder { let hubs: Registry = Registry() }
final class Stopper: Base {
    func stop() {
        Dependencies.center.removeObserver(self)
        AppEnvironment.current.hubs.removeObserver(self)
        self.hubs.removeObserver(self)
        if let listeners = injected { listeners.removeObserver(self) }
    }
}
