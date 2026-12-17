package fixture

class Cache(private val ignoredName: String) {
    private val unusedLimit = 10
    private var unusedCount = 0
    private val used = 1

    fun size() = used
}
