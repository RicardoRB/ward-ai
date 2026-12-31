struct Point {
    init(x: Int) {}
    func scale() {}
    init() {}
}
struct Mixed {
    init() {}
    #if DEBUG
    var trace = false
    #endif
    init(two: Int) {}
}
