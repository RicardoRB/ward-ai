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
