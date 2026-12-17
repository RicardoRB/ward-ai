package fixture

fun run(items: List<Int>, a: Boolean) {
    for (item in items) {
        println(item)
    }
    while (a) {
        step()
    }
    if (a) {
        println(1)
    } else {
        println(2)
    }
    val value = if (a) 1 else 2
    println(value)
}

fun pick(a: Boolean) = if (a) 1 else 2

fun mapped(items: List<Int>) = items.map { if (it > 1) 1 else 2 }

fun early(a: Boolean): Int {
    return if (a) 1 else 2
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
