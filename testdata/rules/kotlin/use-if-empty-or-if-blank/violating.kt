package fixture

fun f(name: String, items: List<String>): String {
    val a = if (name.isEmpty()) "x" else name
    val b = if (name.isBlank()) "y" else name
    val c = if (items.isEmpty()) emptyList() else items
    return a + b + c
}
