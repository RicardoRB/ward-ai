func show(name: String?) {
    if let name = name { print(name) }
}
final class Page {
    var title: String?
    func show() {
        guard let title = title else { return }
        print(title)
    }
}
