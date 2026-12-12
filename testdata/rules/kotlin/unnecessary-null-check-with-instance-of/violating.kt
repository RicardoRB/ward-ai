package fixture

fun f(a: Any?) {
    if (a != null && a is String) {
        println(a)
    }
    val ok = a != null && a is Int
}
