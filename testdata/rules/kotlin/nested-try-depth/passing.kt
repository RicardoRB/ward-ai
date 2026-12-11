package fixture

fun guarded() {
    try {
        try {
            run()
        } finally {
            stop()
        }
    } finally {
        stop()
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
