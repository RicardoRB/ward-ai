package fixture

fun f(xs: List<String>, name: String?) {
    val a = xs.filterNot { !it.isEmpty() }
    val b = xs.filterNot { it != "a" }
    val c = name.takeUnless { !it.isNullOrEmpty() }
}
