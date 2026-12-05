fun read(path: String): String {
    val text = try {
        load(path)
    } catch (e: IllegalStateException) {
        e.message ?: ""
    } catch (e: RuntimeException) {
        throw IllegalArgumentException(path, e)
    } finally {
        close(path)
    }
    try {
        check(text.isNotEmpty())
    } finally {
        close(text)
    }
    return text
}

fun load(path: String): String = path

fun close(path: String) {
    println(path)
}
