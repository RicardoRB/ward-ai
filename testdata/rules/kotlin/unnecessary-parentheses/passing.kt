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

fun joined(data: LongArray, pos: Int): Long {
    val v = (
        data[pos] and 0xffL shl 8
            or (data[pos + 1] and 0xffL)
        )
    return (
        v and 0xffL shl 8
            or (v and 0xffL)
        )
}

fun checked(offset: Int, size: Int, other: Int): Boolean {
    return (
        offset >= 0 && offset <= size &&
            other >= 0
        )
}
