fun first(item: String?) = item?.let { it.trim() }

fun second(item: String?, other: String) = if (item != null) item.trim() else other

fun third(item: String?, other: String) = if (item == null) other else null

fun fourth(item: String?) {
    if (item != null) {
        println(item)
    }
}
