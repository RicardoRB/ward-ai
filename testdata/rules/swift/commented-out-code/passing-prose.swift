final class Store {
    func explanation() {
        // The loader reads the index first and then the rows,
        // because the order of the rows decides which one wins
        // when two of them share a key.
        // It never calls flush() on its own.
        // Callers do that through close() instead.
        refresh()
    }

    func twoLines() {
        // Switched off while the migration runs.
        // The old store still holds half of the rows,
        // and reading both would count them twice.
        // store.clear()
        // then the writer has to finish
        // store.save()
        refresh()
    }

    func usage() {
        // The usage of the store is simple enough to show here,
        // and every caller of this type does the same steps
        // in the same order, so there is nothing to guess:
        // store.clear()
        // store.reload()
        // store.save()
        refresh()
    }

    func shown() {
        // Here is an example of the whole cycle of a store
        // that a new caller can copy as it stands.
        // store.clear()
        // then wait for it to settle
        // store.reload()
        // store.save()
        refresh()
    }

    func sentences() {
        // Reading is cheap (mostly).
        // Writing is not (ever).
        // Deleting costs the most (always).
        refresh()
    }

    func alternative() {
        // A callback rather than the async form. The difference is tiny,
        // but it adds up with a load per cell, which is why this stays.
        // The async version:
        //
        //     let task = pipeline.load()
        //     task.observe(handler)
        //     task.resume()
        //     task.wait()
        refresh()
    }
}
