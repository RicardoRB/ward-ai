package fixture

/**
 * A pair.
 * @param A the first kind
 * @param first the first value
 * @param third the missing value
 */
class Pair<A, B>(val first: A, val second: B)

/**
 * Bracketed names are read as names.
 * @param [A] the kind
 * @param [missing] the missing value
 */
class Bracketed<A>(val first: A)
