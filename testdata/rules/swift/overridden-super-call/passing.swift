class Screen: UIViewController {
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
    let text = "override func viewDidLoad() {}"
}
