final class Store {
    func long() {
        // Switched off while the migration runs.
        // The old store still holds half of the rows,
        // and reading both would count them twice,
        // which the totals page cannot show.
        // We turn this back on in the next release.
        // store.clear()
        // store.reload()
        // store.save()
        refresh()
    }

    func inside() {
        // guard let first = items.first else { return }
        // then we wait for the writer to finish
        // process(first)
        // and only now is it safe to drop it
        // items.removeFirst()
    }

    func between() {
        // if ready {
        // Note the order here, the cache goes first
        //     cache.clear()
        //     store.save()
        // }
    }

    func followed() {
        // cache.clear()
        // cache.reset()
        // cache.save()
        // The three calls above ran on every launch.
        // That made the first screen slow to appear,
        // so they are off until the loading moves away
        // from the main thread, which is not planned
        // before the spring.
        refresh()
    }

    func casts() {
        // value as? String ?? fallback()
        // flag is Bool ? on() : off()
        // private var cache = Cache()
    }
}
