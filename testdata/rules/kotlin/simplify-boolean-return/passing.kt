package fixture

fun positive(x: Int): Boolean {
    if (x > 0) {
        return true
    }
    return false
}

fun same(x: Int, y: Int): Boolean {
    if (x > 0) {
        return true
    } else {
        return y > 0
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
