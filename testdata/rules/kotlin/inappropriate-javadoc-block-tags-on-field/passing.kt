package fixture

class Holder {
    /**
     * The limit.
     * @see Holder
     * @since 1.0
     */
    val limit = 1

    /**
     * Reads the limit.
     * @return the limit
     */
    fun read() = limit
}

val text = "@return the limit"
// @return the limit

fun local(): Int {
    /**
     * @return not a property, so nothing reads this
     */
    val value = 1
    return value
}
