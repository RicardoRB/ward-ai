import Foundation

// support/ReceiversNegative.swift calls these names, never on something known to be the type
final class Vault {
    static let shared = Vault()

    func seal(tight: Bool) {
        if tight { print("s") }
    }

    func open(wide: Bool) {
        if wide { print("o") }
    }
}

class Engine {
    func start(cold: Bool) {
        if cold { print("c") }
    }
}

final class Turbo: Engine {
    override func start(cold: Bool) {
        super.start(cold: cold)
    }
}
