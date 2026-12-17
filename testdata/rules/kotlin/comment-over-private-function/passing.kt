package fixture

class Box {
    /** Computes the public total. */
    fun total(): Int = 0

    // Computes the hidden total.
    private fun hidden(): Int = 0

    private fun other(): Int = 0
}

val text = "/** Computes the hidden total. */ private fun total() {}"
