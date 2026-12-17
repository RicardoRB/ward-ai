class Loader {
    func run() {
        let text = "[unowned self]"
        // [unowned self]
        fetch { [weak self] in
            self?.done()
        }
    }
}
