package fixture

fun run(items: List<Int>) {
    items.forEach {
        a()
        b()
        c()
        d()
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
