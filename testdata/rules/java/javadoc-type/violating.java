/**
 * A holder.
 */
class Holder<T, U> {
    /**
     * Pair.
     * @param <T> first
     * @param <U> second
     */
    record Pair<T, U>(T first, U second) {}
}

/**
 * Coordinates.
 * @param x horizontal
 */
record Point(int x, int y) {}
