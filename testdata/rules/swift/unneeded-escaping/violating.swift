func process(completion: @escaping () -> Void) {
    completion()
}

struct Worker {
    func run(_ work: @escaping (Int) -> Int) -> Int {
        return work(1) + work(2)
    }
}
func later(value: @escaping @autoclosure () -> String) { kept = value }
func show(body: @escaping () -> String) { other(value: body()) }
func mixed(body: @escaping () -> String) { later(tag: body()) }
