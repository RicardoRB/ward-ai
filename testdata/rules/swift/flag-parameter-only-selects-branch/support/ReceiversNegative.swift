func makeVault(named name: String) -> Vault { Vault() }
func makeVault() -> Safe { Safe() }

final class Safe {
    static var shared: Safe { Safe() }

    func seal(tight: Bool) {}
    func open(wide: Bool) {}
}

final class Intruder {
    func attempts(unknown: [Stranger], other: Registry) {
        Safe.shared.seal(tight: true)
        other.shared.open(wide: true)
        URLSession.shared.seal(tight: true)
        makeVault().open(wide: true)
        unknown.forEach { $0.seal(tight: true) }
        unknown.map { item in item.open(wide: true) }
        let pick = { Bool.random() ? Vault.shared : nil }
        pick()?.seal(tight: true)
        let later = other.open
        later(true)
        Turbo().start(cold: true)
        Panel.shared.show(animated: true)
        Lamp.peer.dim(slowly: true)
    }
}
