let retries = 2
let limit = 0
let step = 1
let floor = -1

let ratio = 1.0

struct Limits {
    static let timeout = 30
    static let ratio = 2.75
    static let floor = -273
}
func setup() {
    let width = 640
    let scale = 3.5
    let a = 7, b = 9
}

enum Code: Int {
    case missing = 404
    case gone = -410, busy = 503
}
#if swift(>=5.9) && compiler(<6.2)
let feature = 1
#endif
struct Clock {
    static let secondsPerDay = 24 * 60 * 60
    static let window: Int = 7 * 24
}
let halfDay = 12 * 60
func watch() {
    if #available(iOS 17, macOS 14.0, *) {}
}
@available(iOS 16.4, *)
func modern() {}
