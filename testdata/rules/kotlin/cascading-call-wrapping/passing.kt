package fixture

fun f(items: List<String>) {
    val a = items.filter { it.isNotEmpty() }.map { it.trim() }.toList()
    val b = items
        .filter { it.isNotEmpty() }
        .map { it.trim() }
        .toList()
    val c = items.filter { it.isNotEmpty() }
    val text = "items\n.filter {}.map {}"
    // items
    //     .filter { }.map { }
}
