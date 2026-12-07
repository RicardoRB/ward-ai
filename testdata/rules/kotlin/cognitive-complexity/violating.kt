package fixture

fun deep(a: Int, b: Int): Int {
    for (i in 0..a) {
        if (i > 0) {
            while (b > 0) {
                if (a > b && b > 0) {
                    when (a) {
                        1 -> return 1
                    }
                }
                if (a < b) {
                    return 2
                }
            }
        }
    }
    return 0
}

// Counting difference from detekt CognitiveComplexMethod (#841): every && adds one here, so a
// chain of 16 operands scores 15 and one more operand makes 16. detekt scores a run of the same operator once.
fun longAndChain(a: Boolean): Boolean {
    return a && a && a && a && a && a && a && a && a && a && a && a && a && a && a && a && a
}
