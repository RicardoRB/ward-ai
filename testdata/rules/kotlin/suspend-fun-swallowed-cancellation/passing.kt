package fixture

fun plain(): Int {
    return runCatching { 1 }.getOrDefault(0)
}
suspend fun careful(): Int {
    return try {
        1
    } catch (e: IllegalStateException) {
        0
    }
}
// suspend fun x() = runCatching { 1 }
val text = "suspend fun x() = runCatching { 1 }"
fun label(text: String) = text.trim()
suspend fun parse(path: String): Int? {
    val parsed = runCatching {
        label(path).toInt()
    }.getOrNull()
    return runCatching { parsed?.let { it + 1 } }.getOrNull()
}
