class Reader(private val names: List<String>) {
    fun open(): MutableList<String> = names as MutableList<String>

    fun first(items: Set<Int>) = items as? MutableSet<Int>
}

fun fixed() = listOf(1, 2) as MutableList<Int>

fun unknown(value: Any) = value as MutableList<String>
