package fixture

fun read(path: String) {
    try {
        open(path)
    } catch (e: Exception) {
    }
}
