package fixture

fun check(a: Boolean, b: Boolean) {
    if (a && b) {
        run()
    }
    if (a) {
        if (b) {
            run()
        } else {
            stop()
        }
    }
    if (a) {
        if (b) {
            run()
        }
        stop()
    }
    if (a) {
        run()
    } else {
        if (b) {
            stop()
        }
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
