func f(xs: [Int]) {
    outer: for x in xs {
        break outer
    }
}
// outer: for x in xs {
let ward1032_0 = "outer: for x in xs {"
/*
func f(xs: [Int]) {
    outer: for x in xs {
        print(x)
    }
}
*/
let ward1032Block = """
func f(xs: [Int]) {
    outer: for x in xs {
        print(x)
    }
}
"""
