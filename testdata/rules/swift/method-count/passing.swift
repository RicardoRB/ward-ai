struct Small {
    func a() {}
    func b() {}
}
struct Wrapper {
    func a() {}
    struct Inner {
        func x() {}
        func y() {}
    }
}
// func a() {} func b() {} func c() {}
let text = "func a() {} func b() {} func c() {}"
struct Nested {
    func a() {
        func one() {}
        func two() {}
        func three() {}
    }
    init() {
        func four() {}
        func five() {}
    }
    var size: Int {
        func six() {}
        return 0
    }
    let make = {
        func seven() {}
    }
}
