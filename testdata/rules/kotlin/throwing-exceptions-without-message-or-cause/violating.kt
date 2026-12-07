package fixture

fun check(value: Int) {
    if (value < 0) {
        throw IllegalStateException()
    }
    if (value > 10) {
        throw Exception()
    }
    if (value == 5) {
        throw IllegalStateException("five")
    }
}

fun trace() = Exception().stackTrace.run { copyOfRange(1, size) }

fun kept() {
    val failure = RuntimeException()
    println(failure)
}

fun qualified() = java.lang.Exception().message

fun early(): Array<StackTraceElement> {
    return Throwable().stackTrace
}
