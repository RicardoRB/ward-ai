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
