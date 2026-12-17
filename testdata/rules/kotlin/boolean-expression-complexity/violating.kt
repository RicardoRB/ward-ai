package fixture

fun f(a: Boolean, b: Boolean, c: Boolean, d: Boolean, e: Boolean) {
    val x = a && b && c && d && e
    val y = (a && b) || (c && d) || e && a
}
