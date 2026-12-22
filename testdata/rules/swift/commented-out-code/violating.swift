import Foundation

final class Cache {
    private let store = Store()

    func load() {
        // let entries = store.read()
        // if entries.isEmpty {
        //     rebuild()
        // }
        refresh()
    }

    // func legacy() {
    //     old.run()
    //     old.stop()
    // }

    func reset() {
        // cache.clear()
        // cache.reset()
        // cache.save()
        refresh()
    }

    func tune() {
        // timeout = 30
        // retries += 1
        // verbose = true
        refresh()
    }

    func again() {
        // guard let first = items.first else { return }
        // process(first)
        // items.removeFirst()
    }

    func wait() {
        // for item in items {
        //     item.cancel()
        // }
        // await flush()
    }

    func noted(total: Int) {
        // TODO: restore once the gateway is back
        // if total > 100 {
        //     charge(total)
        // }
        refresh()
    }

    func explained(total: Int) {
        // Disabled until the backend ships.
        // It is waiting for the new contract.
        // let fee = total / 10
        // charge(fee)
        // log(fee)
        refresh()
    }

    func followed() {
        // cache.clear()
        // cache.reset()
        // cache.save()
        // TODO: bring these back
        refresh()
    }

    func closed() {
        // cache.clear()
        // cache.reset()
        // cache.save()
        // until the store is migrated, this stays off
        refresh()
    }
}
