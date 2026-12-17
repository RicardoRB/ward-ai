package fixture

class Both(val x: Int) {
    override fun equals(other: Any?): Boolean = other is Both

    override fun hashCode(): Int = x
}

class Neither(val x: Int)

data class Value(val x: Int)

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
