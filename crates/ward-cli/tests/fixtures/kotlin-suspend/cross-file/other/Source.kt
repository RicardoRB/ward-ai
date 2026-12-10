package other

interface Source {
    val remaining: Int
    suspend fun awaitContent(min: Int = 1): Boolean
}
