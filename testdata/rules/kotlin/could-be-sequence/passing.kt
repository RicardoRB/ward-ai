fun short(items: List<String>) = items.map { it.trim() }.filter { it.isNotEmpty() }

fun lazy(items: List<String>) =
    items.asSequence().map { it.trim() }.filter { it.isNotEmpty() }.map { it.lowercase() }.toList()

fun split(items: List<String>) = items.map { it.trim() }.filter { it.isNotEmpty() }.first().map { it.uppercase() }

val note = "items.map { it }.filter { it }.map { it }"

// items.map { it }.filter { it }.map { it } builds three lists
