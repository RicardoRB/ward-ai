package fixture

fun f(a: Int): Int = a + 1

fun h(
    a: Int,
    b: Int,
): Int = a + b

fun block(): Int {
    return 1
}

class Box {
    // fun g(): Int
    //     = 2
    val text = "fun g(): Int\n = 2"
}
