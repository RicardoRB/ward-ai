package fixture

fun f(a: Int, b: Int, pair: Pair<Int, Int>): Int {
    val c = (a + b) * 2
    println((a + b) * 2)
    val (q, r) = pair
    val s = a + (b * 2)
    // val d = (a + b)
    val text = "val d = (a + b)"
    return (a + b) * q + r + s + c
}
