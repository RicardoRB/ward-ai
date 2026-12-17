struct Settings {
    var retries: Int = 3
    let label: String = "ward", limit: Int = 10
    static var shared: Settings = Settings()
    var pending: [String]
    var computed: Int { 1 }

    func total(items: [Int]) -> Int {
        let base: Int = 1
        let (low, high) = (1, 2)
        let _ = items.count
        if let first = items.first {
            return first + base + low + high
        }
        for item in items {
            print(item)
        }
        return 0
    }
}
// var retries = 3
let ward1032_0: String = "var retries = 3"
