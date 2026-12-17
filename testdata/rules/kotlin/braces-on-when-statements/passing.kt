package fixture

fun f(x: Int) {
    when (x) {
        1 -> println(1)
        2 -> {
            println(2)
            println(3)
        }
        3 -> { println(4); println(5) }
        else -> println(6)
    }
    val text = "when (x) { 1 -> { println(1) } }"
    // 1 -> { println(1) }
}
