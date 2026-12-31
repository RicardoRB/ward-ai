func run() {
    var count = 0
    count += 1
    print(count)
}
// count = count + 1
let ward1032_0 = "count = count + 1"

func scale(a: Int, v: Int) {
    var total = a
    total = total * 60 + v
    total = total - v + a
    total = total / 2 * v
    total = total - v - a
    total = total - 1 + 2
    total = total / v / a
    total = total * v / a
    total = total + v > a ? 1 : 0
}

struct Meters {
    var length: Int
    static func -= (lhs: inout Meters, rhs: Meters) {
        lhs = lhs - rhs
    }
    static func += (lhs: inout Meters, rhs: Meters) {
        lhs = lhs + rhs
    }
    static func *= (lhs: inout Meters, rhs: Meters) {
        lhs = lhs * rhs
    }
}

func order(a: Int, b: Int, flag: Bool) {
    var x = a
    x = b + 1
    x = b - x
    x = flag ? x + 1 : x
}

func steps(a: inout Int, b: Int) {
    a = a - 1 + 2
    a = a * b - 1
}
