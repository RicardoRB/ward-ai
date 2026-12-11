package fixture

/**
 * A holder.
 * @param T the kind
 * @property name the name
 * @constructor creates a holder
 */
class Holder<T>(val name: String)

/**
 * Reads.
 * @return the value
 */
fun read() = 1

val text = "@return nothing"
// @return nothing
