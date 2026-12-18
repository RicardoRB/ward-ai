/**
 * A holder.
 * @param <T> the held type
 */
class Holder<T> {}

/**
 * Coordinates.
 * @param x horizontal
 * @param y vertical
 */
record Point(int x, int y) {}

/** No type parameters. */
class Plain {}

class Undocumented<T> {}

/**
 * Generated holder.
 */
@Generated
class Machine<T> {}
