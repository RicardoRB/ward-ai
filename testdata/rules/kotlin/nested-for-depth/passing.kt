package fixture

fun grid(rows: List<Int>) {
    for (a in rows) {
        for (b in rows) {
            run()
        }
    }
    for (c in rows) {
        run()
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
