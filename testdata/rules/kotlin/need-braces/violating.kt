package fixture

fun run(items: List<Int>, a: Boolean) {
    for (item in items) println(item)
    while (a) step()
    if (a) println(1) else println(2)
    println(3)
}
