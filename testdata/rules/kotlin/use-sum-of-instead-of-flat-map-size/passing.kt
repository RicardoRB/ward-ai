package fixture

fun f(xs: List<List<Int>>) {
    val a = xs.sumOf { it.size }
    val b = xs.flatMap { it }.filter { it > 1 }.size
    val c = xs.flatMap { it }.count { it > 1 }
    val d = xs.flatMap { it }
    // xs.flatMap { it }.size
    val text = "xs.flatMap { it }.size"
}
