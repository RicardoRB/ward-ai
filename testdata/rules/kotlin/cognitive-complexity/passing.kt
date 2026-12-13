package fixture

fun shallow(a: Int, b: Int): Int {
    if (a > b) {
        return a
    }
    return b
}

// Counting difference from detekt CognitiveComplexMethod (#841): Ward does not add nesting for a
// lambda and does not count recursion. detekt nests inside run/let/apply and counts the recursive call.
fun lambdasAndRecursion(a: Int): Int {
    return a.let { x ->
        x.run {
            if (x > 0) {
                if (x > 1) {
                    if (x > 2) {
                        lambdasAndRecursion(x - 1)
                    }
                }
            }
            x
        }
    }
}

fun many(x: Int) {
    when (x) {
        0 -> println(0)
        else -> println(-1)
    }
    when (x) {
        1 -> println(1)
        else -> println(-1)
    }
    when (x) {
        2 -> println(2)
        else -> println(-1)
    }
    when (x) {
        3 -> println(3)
        else -> println(-1)
    }
    when (x) {
        4 -> println(4)
        else -> println(-1)
    }
    when (x) {
        5 -> println(5)
        else -> println(-1)
    }
    when (x) {
        6 -> println(6)
        else -> println(-1)
    }
    when (x) {
        7 -> println(7)
        else -> println(-1)
    }
}
