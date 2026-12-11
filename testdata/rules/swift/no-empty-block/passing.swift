func run() {
    print(1)
}
func check(flag: Bool) {
    if flag {
        print(2)
    }
    let callback = { print(1) }
    let text = "func run() {}"
    // func run() {}
}
protocol Task {
    func run()
}
