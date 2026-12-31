class Model {
    var changes = PassthroughSubject<Int, Never>()
}
struct Feed {
    var updates: CurrentValueSubject<Int, Never>
}
var global = PassthroughSubject<Int, Never>()
