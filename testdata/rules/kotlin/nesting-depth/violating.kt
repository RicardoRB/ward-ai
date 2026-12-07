package fixture

fun ifs(a: Boolean, b: Boolean, c: Boolean, d: Boolean) {
    if (a) {
        if (b) {
            if (c) {
                if (d) {
                    println(1)
                }
            }
        }
    }
}

fun mixed(items: List<Int>) {
    try {
        for (item in items) {
            when (item) {
                1 -> while (item > 0) {
                    println(item)
                }
                else -> Unit
            }
        }
    } finally {
        println(0)
    }
}

fun lambdas(a: Boolean, b: Boolean) {
    run {
        a.let {
            if (a) {
                if (b) {
                    println(2)
                }
            }
        }
    }
}

fun afterChain(a: Boolean, b: Boolean, c: Boolean) {
    if (a) {
        if (b) {
            println(3)
        } else if (c) {
            if (a) {
                if (b) {
                    println(4)
                }
            }
        }
    }
}
