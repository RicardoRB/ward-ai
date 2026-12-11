package fixture

interface Source<T> {
    fun next(): T
}

class Plain<t>

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
