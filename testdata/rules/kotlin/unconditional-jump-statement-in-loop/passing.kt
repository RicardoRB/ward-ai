package fixture

fun f(xs: List<Int>): Int {
    for (x in xs) {
        if (x > 1) {
            break
        }
        println(x)
    }
    for (x in xs) {
        println(x)
        continue
    }
    while (xs.isNotEmpty()) {
        if (xs.size > 3) return 1
    }
    for (x in xs) {
        println("break")
    }
    // for (x in xs) { break }
    val text = "while (true) { return }"
    return 0
}

fun skipBlanks(text: String): Int {
    var at = 0
    while (at < text.length) {
        if (text[at] == ' ') {
            at++
            continue
        }
        return at
    }
    while (true) {
        val next = at + 1
        if (next > 3) return next
        at = next
        when (next) {
            2 -> continue
            else -> at++
        }
        return at
    }
    return at
}
