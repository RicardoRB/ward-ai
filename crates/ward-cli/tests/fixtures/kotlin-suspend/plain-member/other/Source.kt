package other

interface Source {
    val remaining: Int
    fun peek(min: Int): Boolean
}
