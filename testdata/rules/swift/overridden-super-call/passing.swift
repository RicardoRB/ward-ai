class Screen: UIViewController {
    let text = "override func viewDidLoad() {}"
    override func viewDidLoad() {
        super.viewDidLoad()
        configure()
    }
    func viewWillAppear(_ animated: Bool) {
        refresh()
    }
    override func other() {
        configure()
    }
    // override func viewDidLoad() {}
}
