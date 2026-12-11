package fixture

fun f(flag: Boolean?, other: Boolean?) {
    if (flag ?: false) {
        println(1)
    }
    while (other ?: true) {
        println(2)
    }
    do {
        println(3)
    } while (flag ?: false)
}
