class Connection {
    deinit {
        close()
    }

    func close() {}
}

struct Value {
    var raw = 0
}

// class Session {} in a comment
let note = "class Session {}"
