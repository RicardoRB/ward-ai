package fixture

fun shallow(a: Boolean, b: Boolean, c: Boolean) {
    if (a) {
        if (b) {
            run()
        }
    }
    if (a) {
        run()
    } else if (b) {
        run()
    } else if (c) {
        run()
    } else {
        run()
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
