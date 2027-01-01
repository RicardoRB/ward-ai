class Watcher {
    deinit {
        center.removeObserver(self)
    }
}
// center.removeObserver(self)
let ward1032_0 = "center.removeObserver(self)"
final class Library {
    let listeners = Registry()
    let hub: Registry
    func stop() {
        listeners.removeObserver(self)
        self.hub.removeObserver(self)
        PHPhotoLibrary.shared().removeObserver(self)
        NotificationCenter.default.removeObserver(other)
    }
}
final class Desk {
    func stop(queue: Registry) {
        queue.removeObserver(self)
        let pool: Registry = makePool()
        pool.removeObserver(self)
        Store.shared.removeObserver(self)
    }
}
final class Payments {
    var maybe: Registry?
    func stop() {
        maybe?.removeObserver(self)
        SKPaymentQueue.default().removeObserver(self)
    }
}
