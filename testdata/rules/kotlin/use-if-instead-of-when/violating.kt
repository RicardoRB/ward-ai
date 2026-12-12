package fixture

fun f() {
    val a = when (x) { 1 -> "a" else -> "b" }
    val b = when { x > 1 -> "a" else -> "b" }
}
