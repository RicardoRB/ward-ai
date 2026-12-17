package fixture

fun f(a: Any?, b: Any?) {
    if (a is String) {
        println(a)
    }
    val c = a != null && a is String?
    val d = a != null && b is String
    val e = a is String && a != null
    // val x = a != null && a is String
    val text = "a != null && a is String"
}
