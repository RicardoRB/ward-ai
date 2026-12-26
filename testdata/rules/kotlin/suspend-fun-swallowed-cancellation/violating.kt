package fixture

suspend fun load(): Int {
    val r = runCatching { fetch() }
    return r.getOrDefault(0)
}
suspend fun other(value: Int): Result<Int> = value.runCatching { delay(value) }
suspend fun fetch(): Int = 1
suspend fun nested(ids: List<Int>) = runCatching { ids.map { fetch() } }
suspend fun referenced() = runCatching(::fetch)
suspend fun drain(queue: Any) = runCatching { for (item in queue) println() }
