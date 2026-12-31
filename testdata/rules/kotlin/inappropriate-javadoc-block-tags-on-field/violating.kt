package fixture

class Holder {
    /**
     * The limit.
     * @param value ignored
     * @return the limit
     */
    val limit = 1
}

/** @return top level */
val top = 1

class Holder {
    companion object {
        /** @return in the companion */
        val inner = 1
    }
}
