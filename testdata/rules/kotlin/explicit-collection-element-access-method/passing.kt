package fixture

fun f(items: List<String>, provider: Provider<String>) {
    val a = items[0]
    val b = items.get(0, 1)
    val c = items?.get(0)
    val d = provider.get()
    val e = items.get(index = 0)
    val text = "items.get(0)"
    // items.get(0)
    val f = listOf(1, 2)[0]
}
