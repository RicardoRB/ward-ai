package fixture

fun <T> identity(value: T): T = value

class Holder<t> {
    fun <R> map(value: R): R = value
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
