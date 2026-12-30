func check(flag: Bool) {
    if flag {
        print(flag)
    }
}

func compare(left: Int, right: Int) {
    switch (left, right) {
    case (1, _): print(left)
    default: print(right)
    }
}
// if (flag) {
let ward1032_0 = "if (flag) {"
/*
func check(flag: Bool) {
    if (flag) {
        print(flag)
    }
}
*/
let ward1032Block = """
func check(flag: Bool) {
    if (flag) {
        print(flag)
    }
}
"""

func closures(values: [Int], total: Int) {
    if (values.contains { $0 > 0 }) {}
    if (values.filter { $0 > 0 }.isEmpty) {}
    if (make() { total }) {}
    while (total + make() { 1 } == 1) {}
    guard ({ true }()) else { return }
    switch (values.map { $0 }) {
    default: break
    }
}

func opening(a: Bool, b: Bool) {
    if (a) && (b) {}
}
