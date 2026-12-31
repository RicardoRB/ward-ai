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
func hold() {
    let subject = PassthroughSubject<Int, Never>()
}
class Guarded {
    fileprivate let feed = PassthroughSubject<Int, Never>()
    private var last = CurrentValueSubject<Int, Never>(0)
}
protocol Publishing {
    var feed: PassthroughSubject<Int, Never> { get }
}
