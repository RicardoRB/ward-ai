package fixture

open class Base {
    protected fun hook() {}
}

abstract class Template {
    protected abstract fun step()
}

sealed class Node {
    protected val id = 1
}

class Child : Base() {
    protected override fun toString(): String = "child"
}

class Plain {
    private fun hook() {}
}

/** The note. */
val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
