package fixture

fun f(s: String?, t: String) {
    val a = t.let { it.length + 1 }
    val b = t.let { println(it) }
    val c = t.let { it.trim().length }
    val d = t.also { println(it) }
    val e = s?.let { print(it) }
    // val x = t.let { it.length }
    val text = "t.let { it.length }"
}
