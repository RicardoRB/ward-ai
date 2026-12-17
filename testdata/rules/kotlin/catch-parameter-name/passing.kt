package fixture

fun read() {
    try {
        open()
    } catch (e: Exception) {
        log(e)
    } catch (ioError: java.io.IOException) {
        log(ioError)
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
