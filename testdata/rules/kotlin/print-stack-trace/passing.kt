package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: Exception) {
        logger.warn("failed", e)
    }
}
// e.printStackTrace()
val ward1032_0 = "e.printStackTrace()"
