package fixture

fun names(items: List<String>) = items.map { item -> item.length }

fun pairs(items: Map<String, Int>) = items.map { (key, value) -> key + value }

fun skip(items: Map<String, Int>) = items.map { _, value -> value }

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
