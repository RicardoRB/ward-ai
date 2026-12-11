package fixture

fun f(xs: List<Int>) {
    xs.map { return@map it + 1 }
    xs.map { x ->
        return@map x
    }
}
