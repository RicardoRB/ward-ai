package fixture

fun f(items: List<String>) {
    items.map { it.trim() }
    items.forEach { item ->
        println(item)
        println(item.length)
    }
    items.forEach {
        println("no parameter read")
        println(1)
    }
    items.forEach {
        listOf(1).map { it + 1 }
    }
    items.forEach {
        println(items.it)
    }
    val text = "items.forEach {\n it \n}"
    // items.forEach {
    //     println(it)
    // }
}

fun nested(items: List<String>) {
    items.forEach {
        run {
            println(it)
            println(it.length)
        }
    }
}
