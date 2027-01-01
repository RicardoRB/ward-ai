package fixture

/**
 * Loads a thing.
 *
 * @param key the key
 * @version 2
 * @serial included
 * @return the thing
 */
fun load(key: String): String = key

class Store {
    /** @version 3 */
    companion object {
        /** @serial */
        const val NAME = "store"
    }

    /** @response 200 */
    @Deprecated("old")
    fun old() = Unit

    fun local() {
        /** @path id */
        val here = 1
    }
}
