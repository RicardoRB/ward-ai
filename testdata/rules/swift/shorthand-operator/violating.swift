func run() {
    var count = 0
    count = count + 1
    print(count)
}

func combine(extra: Int, factor: Int) {
    var sum = extra
    sum = sum + extra * factor
    sum = sum + extra + factor
    sum = sum * extra * factor
    sum = sum - extra * factor
    sum = sum + extra << factor
}

struct Meters {
    var length: Int
    static func -= (lhs: inout Meters, rhs: Meters) {
        lhs.length = lhs.length - rhs.length
    }
    static func += (lhs: inout Meters, rhs: Meters) {
        var sum = rhs.length
        sum = sum + lhs.length
        lhs = lhs - rhs
    }
}

func drift(a: inout Int, b: Int, c: Int) {
    a = a + b - c
}
