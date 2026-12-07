struct Settings {
    var retries = 3
    let label = "ward", limit = 10
    static var shared = Settings()
    class Loader {
        class var kind = "loader"
    }

    func total() -> Int {
        let base = 1
        var extra = Int(2)
        return base + extra
    }
}
