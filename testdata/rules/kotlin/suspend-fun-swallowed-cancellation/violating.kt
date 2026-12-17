package fixture

suspend fun load(): Int {
    val r = runCatching { 1 }
    return r.getOrDefault(0)
}
suspend fun other(value: Int): Result<Int> = value.runCatching { value + 1 }
