import com.google.common.annotations.VisibleForTesting

class Cache {
    @VisibleForTesting
    internal fun size() = 1

    @VisibleForTesting
    protected val hits = 0

    val note = "@VisibleForTesting"

    // @VisibleForTesting is written on the line above
    fun total() = 2
}
