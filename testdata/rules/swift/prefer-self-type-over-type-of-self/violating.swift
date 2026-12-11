class View {
    func name() -> String {
        return String(describing: type(of: self))
    }
}
