@MainActor
final class Owner {
    isolated deinit {
        print("end")
    }
}

final class Names {
    var isolated: Int { 1 }
    var nonisolated = 0
    var copy = isolated
    deinit {}

    func nonisolated(isolated: Int) -> Int {
        isolated(isolated)
        nonisolated = isolated
        nonisolated
        struct Local {}
        return nonisolated
    }
}

enum Word {
    case isolated, nonisolated
}
