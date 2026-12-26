import Foundation

/// Reads and writes entries.
///
/// ```swift
/// let cache = Cache()
/// cache.load()
/// cache.reset()
/// ```
final class Cache {
    /// Resets the cache. Example:
    ///     cache.clear()
    ///     cache.reset()
    ///     cache.save()
    func reset() {
        // Only two lines of code are not reported: the run is shorter than three.
        // cache.clear()
        // cache.save()
        refresh()
    }

    func prose() {
        // We load the entries first and then rebuild the index,
        // because the order of the entries decides which one wins
        // when two of them share a key.
        refresh()
    }

    func notes() {
        // TODO: remove this when the store is migrated
        // FIXME: the retry count is wrong
        // NOTE: see the ticket for details
        refresh()
    }

    // MARK: - Helpers
    // swiftlint:disable line_length
    // swiftformat:disable all
    func helper() {}

    func words() {
        // first
        // second
        // third
        refresh()
    }

    func separators() {
        // ----------------
        // load the entries
        // ----------------
        refresh()
    }

    func block() {
        /*
         let entries = store.read()
         if entries.isEmpty {
             rebuild()
         }
         */
        refresh()
    }

    func trailing() {
        refresh() // cache.clear()
        refresh() // cache.reset()
        refresh() // cache.save()
    }

    func split() {
        // cache.clear()
        // cache.reset()

        // cache.save()
        refresh()
    }

    func mixed() {
        // cache.clear()
        // then wait for the store to settle
        // cache.save()
        refresh()
    }

    func text() -> String {
        let code = """
        cache.clear()
        cache.reset()
        cache.save()
        """
        return code
    }

    func usage() {
        // Call it like this:
        // cache.clear()
        // cache.reset()
        // cache.save()
        refresh()
    }

    func example() {
        // An example of a full reset
        // cache.clear()
        // cache.reset()
        // cache.save()
        refresh()
    }

    func short() {
        // TODO: restore once the gateway is back
        // cache.clear()
        // cache.save()
        refresh()
    }

    func mentions() {
        // TODO: call cache.clear() before cache.save()
        // We call load() first and then rebuild() the index,
        // because save() fails when the index is stale
        // and close() does not flush it.
        refresh()
    }
}
