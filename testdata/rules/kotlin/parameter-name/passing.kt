package fixture

fun send(message: String, retryCount: Int) {
    deliver(message, retryCount)
}

class Point(val x: Int) {
    override fun equals(Other: Any?): Boolean = true
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
