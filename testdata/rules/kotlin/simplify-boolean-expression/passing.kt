package fixture

fun check(flag: Boolean, other: Boolean) {
    if (flag) run()
    if (flag && other) run()
    if (!flag) run()
    if (flag == other) run()
    while (true) run()
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
