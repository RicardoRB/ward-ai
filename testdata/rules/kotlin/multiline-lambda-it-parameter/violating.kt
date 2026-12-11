package fixture

fun f(items: List<String>) {
    items.forEach {
        println(it)
        println(it.length)
    }
    items.map {
        it.trim()
            .lowercase()
    }
}
