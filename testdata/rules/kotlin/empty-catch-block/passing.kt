package fixture

fun read(path: String) {
    try {
        open(path)
    } catch (e: Exception) {
        log(e)
    }
    try {
        open(path)
    } catch (e: Exception) {
        // the file may be gone, which is fine here
    }
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
