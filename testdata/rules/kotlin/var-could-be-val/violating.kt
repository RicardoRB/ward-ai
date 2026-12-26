package fixture

fun total(values: List<Int>): Int {
    var sum = 0
    return values.size + sum
}

fun inIf(items: List<Int>): Int? {
    var closed: Int? = null
    var steps = 0
    while (closed == null && steps < items.size) {
        if (items[steps] > 1) {
            closed = items[steps]
        }
        steps++
    }
    return closed
}

fun inTry(source: String): List<String>? {
    var tokens: List<String>? = null
    val thread =
        Thread {
            try {
                tokens =
                    source
                        .split(",")
                        .toList()
            } catch (e: IllegalStateException) {
                throw e
            }
        }
    thread.start()
    thread.join()
    return tokens
}

fun skip(text: String): Int {
    var skipped = 0
    for (i in text.indices) {
        skipped +=
            when (text[i]) {
                ' ' -> 1
                else -> return i
            }
    }
    return skipped
}
