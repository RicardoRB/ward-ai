class Screen {
    func refresh() {}
    var title = ""
    static let identifier = "screen"
    init() {}
}

enum Mode {
    func describe() -> String { "mode" }
    case fast
}

protocol Source {
    var count: Int { get }
    associatedtype Item
}

struct Box {
    public static func make() -> Box { Box() }
    var width = 0
    @IBOutlet private var label: UILabel!
    let height = 0
}

struct Table {
    var rows = 0
    var columns = 0
    enum Axis { case row }
}
