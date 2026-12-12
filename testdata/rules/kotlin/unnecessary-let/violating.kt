package fixture

fun f(s: String?, t: String) {
    val a = t.let { it.length }
    val b = t.let { it.trim() }
    val c = s?.let { it.length }
}
