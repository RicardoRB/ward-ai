package fixture

fun check(value: Int) {
    if (value < 0) {
        throw IllegalStateException("negative")
    }
    if (value > 10) {
        throw Exception("too large")
    }
    if (value == 5) {
        throw IllegalStateException("five")
    }
}

fun trace() = Exception("trace").stackTrace

fun kept() {
    val failure = RuntimeException("kept")
    println(failure)
}

fun other() = IllegalFormatException().message

fun named(exception: () -> Unit) = exception()

fun withBlock() = Exception { }
// throw IllegalStateException()
val ward1032_0 = "throw IllegalStateException()"
