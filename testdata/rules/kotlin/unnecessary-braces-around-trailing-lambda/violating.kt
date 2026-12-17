package fixture

fun f(xs: List<Int>) {
    val a = xs.map({ it + 1 })
    val b = xs.fold(0, { acc, x -> acc + x })
    xs.forEach({ println(it) })
}
