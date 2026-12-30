package fixture

fun f(x: Int) {
    when (x) {
        1 -> { println(1) }
        2 -> {
            println(2)
        }
        else -> { println(3) }
    }
}

fun call(x: Int) {
    when (x) {
        1 -> { println(x) }
        else -> println(0)
    }
}
