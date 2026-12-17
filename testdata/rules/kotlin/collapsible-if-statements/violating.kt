package fixture

fun check(a: Boolean, b: Boolean) {
    if (a) {
        if (b) {
            run()
        }
    }
}
