func run() {
    fetch { [weak self] in
        guard let self = self else { return }
        if let other = thing { other.done() }
        if let name = self.name { print(name) }
        let text = "if let me = self"
        // if let me = self
    }
}
func backticked() {
    fetch { [weak self] in
        guard let `self` = self else { return }
        self.finish()
    }
    fetch { [weak self] in
        if let `self` = self { self.finish() }
        if var `self` = self { self.finish() }
    }
}
