package fixture

class Sheet {
    fun copy(): Sheet = Sheet()

    fun clone(depth: Int): Sheet = Sheet()
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
