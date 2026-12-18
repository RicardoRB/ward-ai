fun first(item: String?) = if (item != null) { item.trim() } else null

fun second(item: String?, other: String) = if (item == null) null else other
