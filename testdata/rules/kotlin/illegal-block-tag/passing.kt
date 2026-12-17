package fixture

/**
 * Loads a thing.
 *
 * @param key the key
 * @return the thing
 * @throws IllegalStateException when the thing is missing
 * @see load
 * @since 1.0
 */
fun load(key: String): String = key

val text = "@version 2"
// @version 2
