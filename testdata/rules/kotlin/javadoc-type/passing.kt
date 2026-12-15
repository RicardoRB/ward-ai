package fixture

/**
 * A pair.
 * @param A the first kind
 * @param B the second kind
 * @param first the first value
 */
class Pair<A, B>(val first: A, val second: B)

/**
 * No tags at all.
 */
class Plain

/**
 * Bracketed names are valid KDoc.
 * @param [A] the first kind
 * @param [first] the first value
 * @param B the second kind
 */
class Bracketed<A, B>(val first: A, val second: B)

val text = "@param X"
// @param X
