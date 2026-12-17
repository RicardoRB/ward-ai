class Screen: UIViewController {
    override func viewDidLoad() {
        configure()
    }
    override func viewWillAppear(_ animated: Bool) {
        refresh()
    }
}
