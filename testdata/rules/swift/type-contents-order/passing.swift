class Screen {
    typealias Handler = () -> Void

    struct Row {}

    static let identifier = "screen"

    var title = ""
    private let count = 0

    @IBInspectable var radius = 0.0
    @IBOutlet private var label: UILabel!

    init() {}

    static func make() -> Screen { Screen() }

    override func viewDidLoad() {
        super.viewDidLoad()
    }

    @IBAction func tapped() {}

    func refresh() {}

    subscript(index: Int) -> Int { index }

    deinit {}
}

enum Mode {
    case fast
    case slow

    func describe() -> String { "mode" }
}

protocol Source {
    associatedtype Item
    var count: Int { get }
    func next() -> Item
}

extension Screen {
    var subtitle: String { title }
    func reload() {}
}

struct Plain {
    func first() {}
    func second() {}
}

struct Grid {
    enum Axis { case row }
    var cells = 0
    var rows = 0
}
