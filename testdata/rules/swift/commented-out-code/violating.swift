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
}
