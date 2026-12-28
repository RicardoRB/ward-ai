package fixture

/**
 * A counter.
 * [shown] - the public state
 * [hidden] is not a property of this class.
 */
class Counter {
    val shown = 1
}

/**
 * A holder.
 * [shown] - the public state
 */
class Holder {
    val shown = 1

    class Inner {
        private val hidden = 0
    }
}

class Plain {
    // [hidden] in a comment
    private val hidden = "[hidden]"
}

/**
 * A limiter.
 * Call [limit] to change the rate, and see [burst] and [Mode].
 */
class Limiter {
    private var limit = 0
    private val burst = 1
    private val Mode = 2

    fun limit(perSecond: Int) {
        limit = perSecond
    }

    companion object {
        fun burst() = 1
    }

    enum class Mode { FAST }
}
