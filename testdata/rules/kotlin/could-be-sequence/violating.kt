fun names(): List<String> =
    listOf("a", "b").map { it.trim() }.filter { it.isNotEmpty() }.map { it.lowercase() }

fun unknown(items: List<String>) = items.map { it.trim() }.filter { it.isNotEmpty() }.map { it.lowercase() }
