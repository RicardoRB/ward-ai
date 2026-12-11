package fixture

class Point(val x: Int) {
    override fun equals(other: Any?): Boolean = other is Point && other.x == x

    fun equals(other: Point, strict: Boolean): Boolean = other.x == x
}

class Pair(val x: Int) {
    fun equals(other: Pair): Boolean = other.x == x

    override fun equals(other: Any?): Boolean = false
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
