func process(completion: @escaping () -> Void) {
    completion()
}

struct Worker {
    func run(_ work: @escaping (Int) -> Int) -> Int {
        return work(1) + work(2)
    }
}
