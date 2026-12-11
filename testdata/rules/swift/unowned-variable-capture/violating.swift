class Loader {
    func run() {
        fetch { [unowned self] in
            self.done()
        }
    }
}
