package fixture

class Always {
    override fun equals(other: Any?): Boolean = other is Always
}

class Never {
    override fun equals(other: Any?): Boolean {
        return other is Never
    }
}
// override fun equals(other: Any?): Boolean = true
val ward1032_0 = "override fun equals(other: Any?): Boolean = true"
/*
package fixture

class Always {
    override fun equals(other: Any?): Boolean = true
}

class Never {
    override fun equals(other: Any?): Boolean {
        return false
    }
}
*/
val ward1032Block = """
package fixture

class Always {
    override fun equals(other: Any?): Boolean = true
}

class Never {
    override fun equals(other: Any?): Boolean {
        return false
    }
}
"""
