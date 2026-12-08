package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: Exception) {
        log(e)
    }
    try {
        read(path)
    } catch (t: java.lang.Throwable) {
        log(t)
    }
    try {
        read(path)
    } catch (e: RuntimeException) {
        log(e)
    }
}

fun swallowing(path: String) {
    try {
        read(path)
    } catch (c: CancellationException) {
        log(c)
    } catch (e: Exception) {
        log(e)
    }
}

fun rethrowingAnother(path: String) {
    try {
        read(path)
    } catch (c: kotlin.coroutines.cancellation.CancellationException) {
        throw IllegalStateException(c)
    } catch (e: Exception) {
        log(e)
    }
}
