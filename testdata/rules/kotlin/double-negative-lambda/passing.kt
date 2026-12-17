package fixture

fun f(xs: List<String>, name: String?) {
    val a = xs.filter { !it.isEmpty() }
    val b = xs.filterNot { it.isEmpty() }
    val c = name.takeIf { it != "a" }
    val d = xs.filterNot { it.length > 3 && !it.isEmpty() }
    // xs.filterNot { !it.isEmpty() }
    val text = "xs.filterNot { !it.isEmpty() }"
}
