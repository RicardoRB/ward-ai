package fixture

class Point(val x: Int) {
    override fun equals(other: Any?): Boolean = other is Point && other.x == x
}
// fun equals(other: Point): Boolean = other.x == x
val ward1032_0 = "fun equals(other: Point): Boolean = other.x == x"
