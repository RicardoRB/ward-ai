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
