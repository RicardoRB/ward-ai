struct Account {
    var id = 0
}

extension Account {
    func close() {}
}

class Meter {
    var value = 0
}

extension Meter {
    init(text: String) {
        self.value = 1
    }
}
