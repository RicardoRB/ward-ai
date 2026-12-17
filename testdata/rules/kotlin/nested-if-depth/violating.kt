package fixture

fun deep(a: Boolean, b: Boolean, c: Boolean) {
    if (a) {
        if (b) {
            if (c) {
                run()
            }
        }
    }
}
