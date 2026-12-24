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

final class Panel {
    static let shared = Panel()
    let shared = Panel.shared

    func show(animated: Bool) {
        if animated { print("p") }
    }
}

final class Lamp {
    static let peer = Switch.peer

    func dim(slowly: Bool) {
        if slowly { print("d") }
    }
}

final class Switch {
    static let peer = Lamp.peer
}
