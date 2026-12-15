package fixture

fun f(a: Int, b: Int): Int {
    val c = (a + b)
    println((a * b))
    return (c)
}

fun same(a: Boolean, b: Boolean): Boolean {
    return (a &&
        b)
}
