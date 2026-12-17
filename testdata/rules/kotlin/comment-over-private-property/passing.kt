package fixture

class Box {
    /** The public count. */
    val count = 0

    // The hidden count.
    private val hidden = 0

    private val other = 0
}

val text = "/** The hidden count. */ private val count = 0"
