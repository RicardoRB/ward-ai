class Screen: UIViewController {
    override func loadView() {
        view = UIView()
    }
    override func viewDidLoad() {
        super.viewDidLoad()
    }
    let text = "super.loadView()"
    // super.loadView()
}
class Sheet: UIViewController {
    override func loadView(animated: Bool) {
        super.loadView(animated: animated)
    }
}
