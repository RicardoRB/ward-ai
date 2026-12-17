package fixture

fun f(xs: List<List<Int>>) {
    val a = xs.flatMap { it }.size
    val b = xs.flatMap { it.map { x -> x + 1 } }.count()
}
