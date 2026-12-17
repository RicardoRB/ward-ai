package fixture

fun read() {
    try {
        open()
    } catch (Ex: Exception) {
        log(Ex)
    }
}
