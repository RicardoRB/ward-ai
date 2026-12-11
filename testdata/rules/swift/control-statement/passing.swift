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
