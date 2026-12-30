class Model {
    private var changes: PassthroughSubject<Int, Never>
    var names: [String] = []
}
// var changes = PassthroughSubject<Int, Never>()
let ward1032_0 = "var changes = PassthroughSubject<Int, Never>()"
func emit() {
    var local = PassthroughSubject<Int, Never>()
    let other: CurrentValueSubject<Int, Never>
    send {
        var inner = PassthroughSubject<Int, Never>()
    }
}
