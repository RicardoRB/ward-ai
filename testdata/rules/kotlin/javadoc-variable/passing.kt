package fixture

class Holder {
    /** The limit. */
    val limit = 1

    /** The count. */
    private var count = 0

    fun run() {
        val local = 1
    }
}

/** The text. */
val text = "val limit = 1"
// val limit = 1

/** An expect mirror. */
class Mirror {
    actual val size: Int = 0
}
