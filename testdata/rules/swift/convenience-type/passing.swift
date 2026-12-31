struct Point {
    static let zero = Point(x: 0, y: 0)
    var x: Int
    var y: Int
}

enum Namespace {
    static let name = "x"
}

struct Marked: Equatable {
    static let name = "x"
}

struct Empty {}

// struct Constants { static let a = 1 } in a comment
let note = "struct Constants { static let a = 1 }"

actor Registry {
    static let shared = Registry()
}
class Bridged {
    @objc static func a() {}
}
class Classy {
    @objc class func a() {}
}
class Stored {
    @objc static let a = 1
}
@objcMembers class Exposed {
    static func a() {}
}
class Derived: Base { static let a = 1 }
class Mixed { static let a = 1; var b = 2 }
struct Nothing {}
actor Shared { static let a = 1 }

@Foundation.objcMembers class Bridged {
    static let a = 1
}
