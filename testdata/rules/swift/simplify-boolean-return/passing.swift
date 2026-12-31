func isBig(_ n: Int) -> Bool {
    return n > 10
}
func other(_ n: Int) -> Bool {
    if n > 10 {
        return true
    }
    return false
}
func mixed(_ n: Int) -> Int {
    if n > 10 { return 1 } else { return 2 }
}
// if n > 10 { return true } else { return false }
let text = "if n > 10 { return true } else { return false }"

func matches(_ events: [Event], _ name: String?) -> Bool {
    let found = events.contains { event in
        if case .finished(.success) = event { return true } else { return false }
    }
    if let name = name { return found && !name.isEmpty } else { return false }
}
func modern() -> Bool {
    if #available(iOS 17, *) { return true } else { return false }
}
func older(_ on: Bool) -> Bool {
    if on, #unavailable(iOS 17) { return true } else { return false }
}
func present(_ x: Int?) -> Bool {
    if let _ = x { return true } else { return false }
}
