extension Array {
    func second() -> Element? { count > 1 ? self[1] : nil }
}

struct Plain {
    var id = 0
}

extension Missing {
    func other() {}
}

// extension Plain {} in a comment
let note = "extension Plain {}"

protocol Source {
    func read() -> Int
}

extension Source {
    func readTwice() -> Int { read() * 2 }
}

struct Box {
    var id = 0
}

extension Box: CustomStringConvertible {
    var description: String { "box" }
}

extension Box where Self: Equatable {
    func same() -> Bool { true }
}

struct Amount {
    var value = 0
}

extension Amount {
    init(text: String) {
        self.value = text.count
    }
}
