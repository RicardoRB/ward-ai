package fixture

fun f() {
    val a = when (x) {
            1 -> "a"
            2 -> "b"
            else -> "c"
        }
    val b = if (x == 1) "a" else "b"
    val c = when (x) { else -> "a" }
    // when (x) { 1 -> "a" else -> "b" }
    val text = "when (x) { 1 -> \"a\" else -> \"b\" }"
}
