package fixture

fun f(flag: Boolean?, other: Boolean?) {
    if (flag == true) {
        println(1)
    }
    val value = flag ?: false
    val label = if (value) "a" else "b"
    while (other != false) {
        println(label)
    }
    // if (flag ?: false) {}
    val text = "if (flag ?: false) {}"
}
