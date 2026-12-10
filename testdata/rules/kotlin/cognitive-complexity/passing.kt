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
