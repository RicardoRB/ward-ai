package fixture

fun f(a: Boolean, b: Boolean, c: Boolean, d: Boolean, e: Boolean, xs: List<Boolean>) {
    val x = a && b && c || d
    val y = (a && b) || c
    val z = xs.filter { a && b && c }
    val w = listOf(a && b && c, c || d || e)
    if (a && b) {
        println(a || b || c)
    }
    // val v = a && b && c && d && e
    val text = "a && b && c && d && e"
}
