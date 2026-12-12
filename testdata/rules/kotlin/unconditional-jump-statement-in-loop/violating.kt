package fixture

fun f(xs: List<Int>) {
    for (x in xs) {
        println(x)
        break
    }
    while (xs.isNotEmpty()) {
        println(xs)
        return
    }
    do {
        println(xs)
        break
    } while (xs.isEmpty())
}
