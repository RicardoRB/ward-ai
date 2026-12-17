class Totals {
    val base = 21
    val doubled = base * 2
    val later = { limit }
    val lazily by lazy { limit }
    val getter get() = limit
    val text = "limit"
    val named = describe(limit = base)

    // limit is declared below this comment
    fun describe(limit: Int) = limit

    fun read() = limit

    val shadowed = run {
        val limit = 1
        limit
    }

    val limit = 99
}

val one = 1
val two = one + 1
