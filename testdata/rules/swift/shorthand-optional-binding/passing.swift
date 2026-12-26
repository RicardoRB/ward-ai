func show(name: String?) {
    if let title = name { print(title) }
}
// if let name = name { print(name) }
let ward1032_0 = "if let name = name { print(name) }"
final class Page {
    var title: String?
    var owner: String?
    func show() {
        guard let title else { return }
        if let owner { print(owner) }
        print(title)
    }
}
