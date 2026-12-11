package fixture

class AppError(val code: Int) : Exception()

class Failure : RuntimeException() {
    val detail = ""
}

class Counter(var count: Int)

class Session : Closeable {
    var open = true
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
