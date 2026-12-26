nonisolated struct Card {
    let id: Int
}

public nonisolated enum Kind {
    case one
}

nonisolated indirect enum Tree {
    case leaf(Tree)
}

indirect nonisolated enum List {
    case cell(List)
}

nonisolated protocol Loading {}

nonisolated fileprivate final class Cache {}

open nonisolated class Base {}

final nonisolated public class Sealed {}

nonisolated public actor Store {}

nonisolated extension Card {}

nonisolated typealias Id = Int

struct Outer {
    nonisolated struct Inner {}

    @frozen
    nonisolated public struct Frozen {}

    nonisolated
    struct OwnLine {}

    nonisolated(unsafe) static var shared = 0
}

nonisolated
final class Alone {}

nonisolated func load() {}
