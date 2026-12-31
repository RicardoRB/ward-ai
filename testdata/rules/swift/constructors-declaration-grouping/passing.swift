struct Point {
    init(x: Int) {}
    init() {}
    func scale() {}
}

struct Headers {
    private var items: [String] = []

    /// Creates an empty instance.
    init() {}

    /// Creates an instance from the items.
    init(_ items: [String]) {
        self.items = items
    }

    // a plain comment between two initializers
    init(one item: String) {
        items = [item]
    }
}

struct Guarded {
    init() {}
    #if DEBUG
    init(debug: Int) {}
    #else
    init(release: Int) {}
    #endif
    init(two: Int) {}
}

struct Counted {
    init(a: Int, b: Int) {}
    init() {}
    init(a: Int) {}
}
