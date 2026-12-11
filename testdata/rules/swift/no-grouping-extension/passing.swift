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
