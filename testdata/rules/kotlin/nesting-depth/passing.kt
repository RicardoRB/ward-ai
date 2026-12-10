package fixture

fun three(a: Boolean, b: Boolean, c: Boolean) {
    if (a) {
        if (b) {
            if (c) {
                println(1)
            }
        }
    }
}

fun elseIfChain(a: Boolean, b: Boolean, c: Boolean) {
    if (a) {
        if (b) {
            println(2)
        } else if (c) {
            if (a) {
                println(3)
            }
        }
    }
}

fun sequential(items: List<Int>) {
    for (item in items) {
        if (item > 0) {
            println(item)
        }
    }
    for (item in items) {
        when (item) {
            1 -> println(1)
            else -> Unit
        }
    }
}

fun otherCalls(items: List<Int>, a: Boolean, b: Boolean) {
    items.map {
        if (a) {
            if (b) {
                if (a) {
                    if (b) {
                        println(it)
                    }
                }
            }
        }
    }
}

fun chained(a: Boolean, b: Boolean) {
    a.let { println(1) }.also {
        if (a) {
            if (b) {
                println(2)
            }
        }
    }
}
