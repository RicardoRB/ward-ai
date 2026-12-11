package fixture

fun f(name: String, other: String, items: List<String>): String {
    val a = if (name.isEmpty()) "x" else other
    val b = if (name.isEmpty()) "x" else name.trim()
    val c = if (name.isNotEmpty()) name else "x"
    val d = name.ifEmpty { "x" }
    // val e = if (name.isEmpty()) "x" else name
    val text = "if (name.isEmpty()) x else name"
    return a + b + c + d + text
}
