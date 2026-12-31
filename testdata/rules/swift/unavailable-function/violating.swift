func notReady() {
    fatalError("later")
}
class Current {
    func control() { fatalError() }
}
@available(*, deprecated)
class Ageing {
    func use() { fatalError() }
}
class Holder {
    @available(*, unavailable)
    func gone() {}
    func use() { fatalError() }
}
