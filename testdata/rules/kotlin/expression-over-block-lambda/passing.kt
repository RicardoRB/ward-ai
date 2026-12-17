package fixture

fun f(xs: List<Int>) {
    xs.map { it + 1 }
    xs.map { x ->
        println(x)
        return@map x
    }
    xs.forEach { return@forEach }
    val text = "xs.map { return@map 1 }"
    // xs.map { return@map 1 }
}
