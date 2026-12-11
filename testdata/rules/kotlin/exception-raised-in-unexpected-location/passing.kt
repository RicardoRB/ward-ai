package fixture

class Item {
    override fun toString(): String = "item"

    fun load() {
        throw IllegalStateException("no")
    }
}

class Reader {
    fun stream(): Any {
        return object : Any() {
            fun read(): Int {
                throw IllegalStateException("closed")
            }

            override fun toString(): String = "stream"

            fun skip() {
                throw IllegalStateException("closed")
            }
        }
    }
}
// override fun toString(): String {
val ward1032_0 = "override fun toString(): String {"
/*
package fixture

class Item {
    override fun toString(): String {
        throw IllegalStateException("no")
    }

    override fun hashCode(): Int = throw IllegalStateException("no")
}
*/
val ward1032Block = """
package fixture

class Item {
    override fun toString(): String {
        throw IllegalStateException("no")
    }

    override fun hashCode(): Int = throw IllegalStateException("no")
}
"""
